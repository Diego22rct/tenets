use std::io::IsTerminal;

use indexmap::IndexMap;
use owo_colors::OwoColorize;
use serde_json::{Map, Value};
use tenets_core::types::{AnalysisResult, Finding, Framework};

const SCORE_GAUGE_CAP: f64 = 20.0;
const SCORE_GAUGE_SEGMENTS: f64 = 10.0;

pub fn format_result(result: &AnalysisResult, format: &str) -> String {
    match format {
        "json" => format_json(result),
        _ => format_terminal(result, None, None),
    }
}

pub fn format_json(result: &AnalysisResult) -> String {
    let detected_framework = if result.framework.is_empty() {
        "unspecialized"
    } else {
        result.framework.as_str()
    };

    let mut summary = Map::new();
    summary.insert(
        "totalFindings".into(),
        Value::from(result.findings.len() as u64),
    );
    summary.insert("score".into(), tenets_core::js_number(result.score));
    summary.insert("framework".into(), Value::from(detected_framework));

    let grouped = group_findings_by_file(&result.findings);
    let mut files_map = Map::new();
    for (file, file_findings) in grouped {
        let val = serde_json::to_value(file_findings).unwrap_or(Value::Array(Vec::new()));
        files_map.insert(file, val);
    }

    let mut root = Map::new();
    root.insert("summary".into(), Value::Object(summary));
    root.insert("framework".into(), Value::from(detected_framework));
    root.insert(
        "frameworks".into(),
        serde_json::to_value(&result.frameworks).unwrap_or(Value::Array(Vec::new())),
    );
    root.insert("files".into(), Value::Object(files_map));
    root.insert(
        "skippedFiles".into(),
        serde_json::to_value(&result.skipped_files).unwrap_or(Value::Array(Vec::new())),
    );

    serde_json::to_string(&Value::Object(root)).unwrap_or_default()
}

pub fn format_terminal(
    result: &AnalysisResult,
    is_tty: Option<bool>,
    no_color: Option<bool>,
) -> String {
    let use_color = match is_tty {
        Some(tty) => tty && !no_color.unwrap_or(false),
        None => {
            std::io::stdout().is_terminal()
                && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
        }
    };

    let framework_line = format_framework_line(&result.framework, &result.frameworks);
    let body = if result.findings.is_empty() {
        format!("tenets: no violations found\n{framework_line}")
    } else {
        let score_str = tenets_core::js_number_to_string(result.score);
        let gauge = format_score_gauge(result.score, use_color);
        format!(
            "{}\ntenets: {} finding(s), {} findings/KLOC {}\n{}",
            format_findings_by_file(&result.findings, use_color),
            result.findings.len(),
            score_str,
            gauge,
            framework_line
        )
    };

    if result.skipped_files.is_empty() {
        body
    } else {
        format!(
            "{body}tenets: {} file(s) could not be analyzed: {}\n",
            result.skipped_files.len(),
            result.skipped_files.join(", ")
        )
    }
}

fn format_score_gauge(score: f64, use_color: bool) -> String {
    let capped = score.min(SCORE_GAUGE_CAP);
    let filled = tenets_core::math_round((capped / SCORE_GAUGE_CAP) * SCORE_GAUGE_SEGMENTS)
        .clamp(0.0, SCORE_GAUGE_SEGMENTS) as usize;
    let empty = (SCORE_GAUGE_SEGMENTS as usize).saturating_sub(filled);
    let bar = format!("{}{}", "█".repeat(filled), "░".repeat(empty));
    if !use_color {
        return bar;
    }
    if score < 5.0 {
        bar.green().to_string()
    } else if score < 15.0 {
        bar.yellow().to_string()
    } else {
        bar.red().to_string()
    }
}

fn format_framework_line(framework: &str, frameworks: &[Framework]) -> String {
    if !framework.is_empty() && framework != "unspecialized" {
        let names = if !frameworks.is_empty() {
            frameworks
                .iter()
                .map(|f| f.display_name())
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            Framework::from_str_opt(framework)
                .map_or(framework, |f| f.display_name())
                .to_string()
        };
        format!("tenets: framework: {names} (specialized rules applied)\n")
    } else {
        "tenets: framework: not specialized (generic rules applied)\n".into()
    }
}

fn format_findings_by_file(findings: &[Finding], use_color: bool) -> String {
    let grouped = group_findings_by_file(findings);
    grouped
        .into_iter()
        .map(|(file, file_findings)| {
            let lines = file_findings
                .into_iter()
                .map(|f| {
                    let badge_raw = format!("[{}]", f.severity);
                    let badge = if !use_color {
                        badge_raw
                    } else {
                        match f.severity.as_str() {
                            "info" => badge_raw.cyan().to_string(),
                            "warning" => badge_raw.yellow().to_string(),
                            "error" => badge_raw.red().to_string(),
                            _ => badge_raw,
                        }
                    };
                    format!(
                        "  {} {} :{}\n    {}",
                        badge, f.rule_id, f.location.start_line, f.message
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            format!("{file}:\n{lines}")
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn group_findings_by_file(findings: &[Finding]) -> IndexMap<String, Vec<&Finding>> {
    let mut files: IndexMap<String, Vec<&Finding>> = IndexMap::new();
    for finding in findings {
        files
            .entry(finding.location.file.clone())
            .or_default()
            .push(finding);
    }
    files
}
