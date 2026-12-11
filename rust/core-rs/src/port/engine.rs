use std::fs;

use super::adapter::{
    find_project_root, find_source_files, is_source_file_name, parse_files, resolve_path,
};
use super::framework::detect_project_frameworks_typed;
use super::rules::run_all_rules;
use super::types::{AnalysisResult, Finding};

/// Typed entry point used by `rust/app` CLI glue.
pub fn analyze_path(target_path: &str) -> Result<AnalysisResult, String> {
    let resolved = resolve_path(target_path);
    let resolved_str = resolved.to_string_lossy().into_owned();
    let meta = fs::metadata(&resolved).map_err(|_| {
        format!(
            "Error: ENOENT: no such file or directory, stat '{}'",
            resolved.display()
        )
    })?;

    if meta.is_file() {
        if !is_source_file_name(&resolved_str) {
            return Err(format!(
                "Error: '{target_path}' is not a supported TypeScript file (.ts, .tsx)"
            ));
        }

        let project_root = find_project_root(&resolved_str);
        let project_files = find_source_files(&project_root)?;
        let mut files_to_parse = project_files;
        if !files_to_parse.iter().any(|f| resolve_path(f) == resolved) {
            files_to_parse.push(resolved_str.clone());
        }

        let facts = parse_files(&files_to_parse);
        let all_findings = run_all_rules(&facts);

        let findings: Vec<Finding> = all_findings
            .into_iter()
            .filter(|f| resolve_path(&f.location.file) == resolved)
            .collect();
        let skipped_files: Vec<String> = facts
            .skipped_files
            .iter()
            .filter(|f| resolve_path(f) == resolved)
            .cloned()
            .collect();
        let target_loc = facts.file_loc_map.get(&resolved_str).copied().unwrap_or(0);
        let fw = detect_project_frameworks_typed(&project_root, Some(&facts));
        let score = compute_score_typed(&findings, target_loc as f64);

        return Ok(AnalysisResult {
            findings,
            skipped_files,
            score,
            framework: fw.primary,
            frameworks: fw.frameworks,
        });
    }

    let source_files = find_source_files(&resolved_str)?;
    let facts = parse_files(&source_files);
    let findings = run_all_rules(&facts);
    let fw = detect_project_frameworks_typed(&resolved_str, Some(&facts));
    let score = compute_score_typed(&findings, facts.total_loc as f64);

    Ok(AnalysisResult {
        findings,
        skipped_files: facts.skipped_files,
        score,
        framework: fw.primary,
        frameworks: fw.frameworks,
    })
}

pub fn compute_score_typed(findings: &[Finding], total_loc: f64) -> f64 {
    if total_loc == 0.0 {
        return 0.0;
    }
    let mut weighted_sum = 0.0f64;
    for finding in findings {
        weighted_sum += match finding.severity.as_str() {
            "info" => 1.0,
            "warning" => 3.0,
            "error" => 5.0,
            _ => f64::NAN,
        };
    }
    crate::js::math_round((weighted_sum / total_loc) * 1000.0 * 10.0) / 10.0
}
