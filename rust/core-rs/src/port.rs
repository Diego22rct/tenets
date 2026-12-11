//! The Rust port of `src/core/` (Wave 0: core + adapter + rules).

#![forbid(unsafe_code)]

pub mod adapter;
pub mod engine;
pub mod framework;
pub mod rules;
pub mod types;

use serde_json::Value;

use engine::analyze_path;
use framework::detect_project_frameworks_json;

/// Port of `analyze` (`src/core/analyze.ts:22`).
pub async fn analyze(options: Value) -> Result<Value, String> {
    if options.is_null() || crate::js::is_undefined(&options) {
        return Err("TypeError: Cannot read properties of null (reading 'path')".into());
    }
    let Some(path_str) = options.get("path").and_then(Value::as_str) else {
        return Err(
            "TypeError: The \"paths[0]\" argument must be of type string. Received undefined"
                .into(),
        );
    };
    let result = analyze_path(path_str)?;
    serde_json::to_value(result).map_err(|e| e.to_string())
}

/// Port of `detectProjectFrameworks` (`src/core/detect-framework.ts:26`).
pub fn detect_project_frameworks(root_path: String, facts: Option<Value>) -> Result<Value, String> {
    let result = detect_project_frameworks_json(&root_path, facts.as_ref())?;
    serde_json::to_value(result).map_err(|e| e.to_string())
}

/// Port of `computeScore` (`src/core/score.ts:5`).
pub fn compute_score(findings: Value, total_loc: f64) -> Result<f64, String> {
    if total_loc == 0.0 {
        return Ok(0.0);
    }
    let Some(items) = findings.as_array() else {
        return Err("TypeError: findings.reduce is not a function".into());
    };
    let mut weighted_sum = 0.0f64;
    for finding in items {
        if finding.is_null() || crate::js::is_undefined(finding) {
            return Err("TypeError: Cannot read properties of null (reading 'severity')".into());
        }
        let weight = match finding.get("severity").and_then(Value::as_str) {
            Some("info") => 1.0,
            Some("warning") => 3.0,
            Some("error") => 5.0,
            _ => f64::NAN,
        };
        weighted_sum += weight;
    }
    Ok(crate::js::math_round((weighted_sum / total_loc) * 1000.0 * 10.0) / 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn compute_score_weights_and_zero_loc() {
        assert_eq!(compute_score(json!([]), 0.0).unwrap(), 0.0);
        assert_eq!(
            compute_score(json!([{"severity": "warning"}]), -0.0).unwrap(),
            0.0
        );
        let findings = json!([
            {"severity": "info"},
            {"severity": "warning"},
            {"severity": "error"},
        ]);
        assert_eq!(compute_score(findings, 100.0).unwrap(), 90.0);
    }

    #[test]
    fn analyze_rejects_non_ts_file() {
        let err = analyze_path("C:\\Dev\\tools\\best-practices\\package.json").unwrap_err();
        assert!(err.contains("is not a supported TypeScript file (.ts, .tsx)"));
    }

    #[test]
    fn detect_frameworks_handles_empty_facts() {
        let res = detect_project_frameworks("nonexistent-dir".into(), None).unwrap();
        assert_eq!(res["primary"], "unspecialized");
        assert_eq!(res["isSpecialized"], false);
    }
}
