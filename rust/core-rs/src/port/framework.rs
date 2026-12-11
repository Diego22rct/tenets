use std::fs;
use std::path::Path;

use indexmap::IndexSet;
use serde_json::Value;

use super::adapter::resolve_path;
use super::types::{Framework, ParsedFacts, ProjectFrameworkDetection};

fn is_js_truthy(val: Option<&Value>) -> bool {
    match val {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(_) | Value::Object(_)) => true,
    }
}

fn has_dep(pkg: &Value, key: &str) -> bool {
    let mut val: Option<&Value> = None;
    for section in ["dependencies", "devDependencies", "peerDependencies"] {
        if let Some(obj) = pkg.get(section).and_then(Value::as_object)
            && let Some(v) = obj.get(key)
        {
            val = Some(v);
        }
    }
    is_js_truthy(val)
}

fn load_nearest_package_json(start_path: &str) -> Option<Value> {
    let resolved = resolve_path(start_path);
    let mut current_dir = if resolved.is_dir() {
        resolved
    } else {
        resolved.parent().map(Path::to_path_buf).unwrap_or(resolved)
    };

    for _ in 0..6 {
        let candidate = current_dir.join("package.json");
        if candidate.exists() {
            let raw = fs::read_to_string(&candidate).ok()?;
            return serde_json::from_str(&raw).ok();
        }
        let parent = current_dir.parent()?.to_path_buf();
        if parent == current_dir {
            break;
        }
        current_dir = parent;
    }
    None
}

fn detect_from_package_json(root_path: &str, detected: &mut IndexSet<Framework>) {
    if let Some(pkg) = load_nearest_package_json(root_path) {
        if has_dep(&pkg, "hono")
            || has_dep(&pkg, "@hono/node-server")
            || has_dep(&pkg, "@hono/zod-openapi")
        {
            detected.insert(Framework::Hono);
        }
        if has_dep(&pkg, "next") {
            detected.insert(Framework::Nextjs);
        }
        if has_dep(&pkg, "@angular/core") {
            detected.insert(Framework::Angular);
        }
        if has_dep(&pkg, "@nestjs/core") || has_dep(&pkg, "@nestjs/common") {
            detected.insert(Framework::Nestjs);
        }
    }
}

fn detect_from_import_source(source: &str, detected: &mut IndexSet<Framework>) {
    if source == "hono" || source.starts_with("hono/") || source.starts_with("@hono/") {
        detected.insert(Framework::Hono);
    } else if source == "next" || source.starts_with("next/") {
        detected.insert(Framework::Nextjs);
    } else if source == "@angular/core" || source.starts_with("@angular/") {
        detected.insert(Framework::Angular);
    } else if source == "@nestjs/core" || source.starts_with("@nestjs/") {
        detected.insert(Framework::Nestjs);
    }
}

fn finalize(detected: IndexSet<Framework>) -> ProjectFrameworkDetection {
    let frameworks: Vec<Framework> = detected.into_iter().collect();
    if frameworks.is_empty() {
        return ProjectFrameworkDetection {
            primary: "unspecialized".into(),
            frameworks: Vec::new(),
            is_specialized: false,
            display_name: "none".into(),
        };
    }
    let primary = frameworks[0].as_str().to_string();
    let display_name = frameworks
        .iter()
        .map(|f| f.display_name())
        .collect::<Vec<_>>()
        .join(", ");
    ProjectFrameworkDetection {
        primary,
        frameworks,
        is_specialized: true,
        display_name,
    }
}

pub fn detect_project_frameworks_typed(
    root_path: &str,
    facts: Option<&ParsedFacts>,
) -> ProjectFrameworkDetection {
    let mut detected = IndexSet::new();
    detect_from_package_json(root_path, &mut detected);

    if let Some(facts) = facts {
        for imp in &facts.import_facts {
            detect_from_import_source(&imp.source, &mut detected);
        }
        if detected.is_empty() {
            for role in facts
                .function_facts
                .iter()
                .filter_map(|f| f.framework_role.as_ref())
                .chain(
                    facts
                        .class_facts
                        .iter()
                        .filter_map(|c| c.framework_role.as_ref()),
                )
                .chain(
                    facts
                        .export_facts
                        .iter()
                        .filter_map(|e| e.framework_role.as_ref()),
                )
            {
                if role.confidence == "high" {
                    detected.insert(role.framework);
                }
            }
        }
    }

    finalize(detected)
}

pub fn detect_project_frameworks_json(
    root_path: &str,
    facts: Option<&Value>,
) -> Result<ProjectFrameworkDetection, String> {
    let mut detected = IndexSet::new();
    detect_from_package_json(root_path, &mut detected);

    if let Some(facts_val) = facts
        && !crate::js::is_undefined(facts_val)
        && is_js_truthy(Some(facts_val))
    {
        let Some(imports) = facts_val.get("importFacts").and_then(Value::as_array) else {
            return Err("TypeError: facts.importFacts is not iterable".into());
        };
        for imp in imports {
            if let Some(src) = imp.get("source").and_then(Value::as_str) {
                detect_from_import_source(src, &mut detected);
            }
        }
        if detected.is_empty() {
            for key in ["functionFacts", "classFacts", "exportFacts"] {
                let Some(arr) = facts_val.get(key).and_then(Value::as_array) else {
                    return Err(format!("TypeError: facts.{key} is not iterable"));
                };
                for item in arr {
                    if let Some(role) = item.get("frameworkRole").and_then(Value::as_object)
                        && role.get("confidence").and_then(Value::as_str) == Some("high")
                        && let Some(fw_str) = role.get("framework").and_then(Value::as_str)
                        && let Some(fw) = Framework::from_str_opt(fw_str)
                    {
                        detected.insert(fw);
                    }
                }
            }
        }
    }

    Ok(finalize(detected))
}
