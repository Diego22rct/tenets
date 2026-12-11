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
                "Error: '{target_path}' is not a supported source file (.ts, .tsx, .js, .jsx, .mjs, .cjs, .py, .go)"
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
    crate::math_round((weighted_sum / total_loc) * 1000.0 * 10.0) / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_FIXTURE: AtomicUsize = AtomicUsize::new(0);

    fn analyze_fixture(extension: &str, source: &str) -> AnalysisResult {
        let id = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("tenets-polyglot-{}-{id}", std::process::id()));
        fs::create_dir_all(&root).expect("create isolated analyzer fixture");
        let file = root.join(format!("sample.{extension}"));
        fs::write(&file, source).expect("write analyzer fixture");

        let result = analyze_path(&file.to_string_lossy()).expect("analyze supported fixture");
        fs::remove_dir_all(&root).expect("remove isolated analyzer fixture");
        result
    }

    #[test]
    fn cli_engine_analyzes_python_source_end_to_end() {
        let result = analyze_fixture(
            "py",
            "def deep(a, b, c, d, e):\n    if a:\n        if b:\n            if c:\n                if d:\n                    if e:\n                        return 1\n    return 0\n",
        );

        assert!(result.skipped_files.is_empty());
        assert!(
            result
                .findings
                .iter()
                .any(|f| f.rule_id == "kiss/nesting-depth")
        );
    }

    #[test]
    fn cli_engine_analyzes_go_source_end_to_end() {
        let result = analyze_fixture(
            "go",
            "package sample\nfunc Deep(a, b, c, d, e bool) int {\n if a {\n  if b {\n   if c {\n    if d {\n     if e { return 1 }\n    }\n   }\n  }\n }\n return 0\n}\n",
        );

        assert!(result.skipped_files.is_empty());
        assert!(
            result
                .findings
                .iter()
                .any(|f| f.rule_id == "kiss/nesting-depth")
        );
    }
}
