use std::collections::HashSet;
use std::path::Path;

use indexmap::IndexMap;

use super::adapter::resolve_path_from;
use super::types::{
    CallFact, ClassFact, DynamicImportFact, ExportFact, Finding, FunctionFact, ImportFact,
    ParsedFacts,
};

const SRP_FUNCTION_LENGTH_THRESHOLD: usize = 50;
const SRP_CLASS_METHOD_THRESHOLD: usize = 10;
const DRY_MIN_STATEMENTS: usize = 4;
const KISS_COMPLEXITY_THRESHOLD: usize = 10;
const KISS_NESTING_THRESHOLD: usize = 4;

const EXCLUDED_CALLEES: &[&str] = &[
    "Date",
    "Map",
    "Set",
    "WeakMap",
    "WeakSet",
    "Array",
    "Error",
    "RegExp",
    "Promise",
    "URL",
    "URLSearchParams",
    "Buffer",
    "Headers",
    "Request",
    "Response",
    "FormData",
    "Blob",
    "File",
    "ArrayBuffer",
    "Uint8Array",
    "Int32Array",
    "Float32Array",
    "AbortController",
    // NestJS exceptions & utilities
    "HttpException",
    "BadRequestException",
    "UnauthorizedException",
    "NotFoundException",
    "ForbiddenException",
    "NotAcceptableException",
    "RequestTimeoutException",
    "ConflictException",
    "GoneException",
    "PayloadTooLargeException",
    "UnsupportedMediaTypeException",
    "UnprocessableEntityException",
    "InternalServerErrorException",
    "NotImplementedException",
    "HttpVersionNotSupportedException",
    "BadGatewayException",
    "ServiceUnavailableException",
    "GatewayTimeoutException",
    "ImATeapotException",
    "MethodNotAllowedException",
    "Logger",
    // Angular & RxJS primitives / forms / HTTP
    "EventEmitter",
    "BehaviorSubject",
    "Subject",
    "ReplaySubject",
    "AsyncSubject",
    "Observable",
    "Subscription",
    "FormGroup",
    "FormControl",
    "FormArray",
    "FormBuilder",
    "Validators",
    "HttpHeaders",
    "HttpParams",
    "ElementRef",
    "TemplateRef",
    "ViewContainerRef",
    // Hono & Web Standards primitives / routers / exceptions
    "HTTPException",
    "Hono",
    "OpenAPIHono",
    "RegExpRouter",
    "LinearRouter",
    "SmartRouter",
    "PatternRouter",
    "TrieRouter",
    "ReadableStream",
    "WritableStream",
    "TransformStream",
    "TextEncoder",
    "TextDecoder",
    "WebSocket",
    "EventSource",
    "CustomEvent",
    "Event",
    "MessageChannel",
    "MessagePort",
    "BroadcastChannel",
    "DataView",
    "Int8Array",
    "Uint8ClampedArray",
    "Int16Array",
    "Uint16Array",
    "Uint32Array",
    "Float64Array",
    "BigInt64Array",
    "BigUint64Array",
    // Python / Rust / Go / Java / C# / Dart stdlib value & collection types
    "String",
    "Vec",
    "Box",
    "Arc",
    "Rc",
    "HashMap",
    "HashSet",
    "BTreeMap",
    "BTreeSet",
    "PathBuf",
    "Mutex",
    "RwLock",
    "RefCell",
    "Cell",
    "Duration",
    "Instant",
    "ValueError",
    "TypeError",
    "KeyError",
    "RuntimeError",
    "Exception",
    "Path",
    "Decimal",
    "UUID",
    "StringBuilder",
    "ArrayList",
    "LinkedList",
    "List",
    "Dictionary",
    "DateTime",
    "Guid",
    "Regex",
    "Uri",
    "DateTimeOffset",
    "TimeSpan",
    "CancellationTokenSource",
    "Stopwatch",
    "StringBuffer",
];

const FRAMEWORK_ENTRY_ROLES: &[&str] = &[
    "entry-point",
    "route-handler",
    "controller",
    "resolver",
    "gateway",
    "middleware",
    "component",
    "module",
];

pub fn run_all_rules(facts: &ParsedFacts) -> Vec<Finding> {
    let mut out = Vec::new();
    out.extend(srp_function_length(&facts.function_facts));
    out.extend(kiss_nesting_depth(&facts.function_facts));
    out.extend(kiss_cyclomatic_complexity(&facts.function_facts));
    out.extend(dry_exact_duplicate(&facts.function_facts));
    out.extend(srp_class_method_count(&facts.class_facts));
    out.extend(dip_direct_instantiation(&facts.call_facts));
    out.extend(yagni_unused_export(
        &facts.export_facts,
        &facts.import_facts,
        &facts.dynamic_import_facts,
    ));
    out.extend(yagni_single_impl_interface(
        &facts.class_facts,
        &facts.import_facts,
        &facts.export_facts,
    ));
    out
}

fn srp_function_length(facts: &[FunctionFact]) -> Vec<Finding> {
    facts
        .iter()
        .filter(|f| f.loc > SRP_FUNCTION_LENGTH_THRESHOLD)
        .map(|f| Finding {
            rule_id: "srp/function-length".into(),
            principle: "SOLID".into(),
            severity: "warning".into(),
            confidence: "medium".into(),
            message: format!(
                "Function '{}' is {} lines long, exceeding the {}-line threshold",
                f.name, f.loc, SRP_FUNCTION_LENGTH_THRESHOLD
            ),
            location: f.location.clone(),
        })
        .collect()
}

fn kiss_nesting_depth(facts: &[FunctionFact]) -> Vec<Finding> {
    facts
        .iter()
        .filter(|f| f.nesting_depth > KISS_NESTING_THRESHOLD)
        .map(|f| Finding {
            rule_id: "kiss/nesting-depth".into(),
            principle: "KISS".into(),
            severity: "warning".into(),
            confidence: "high".into(),
            message: format!(
                "Function '{}' nests {} levels deep, exceeding the {}-level threshold",
                f.name, f.nesting_depth, KISS_NESTING_THRESHOLD
            ),
            location: f.location.clone(),
        })
        .collect()
}

fn kiss_cyclomatic_complexity(facts: &[FunctionFact]) -> Vec<Finding> {
    facts
        .iter()
        .filter(|f| f.cyclomatic_complexity > KISS_COMPLEXITY_THRESHOLD)
        .map(|f| Finding {
            rule_id: "kiss/cyclomatic-complexity".into(),
            principle: "KISS".into(),
            severity: "warning".into(),
            confidence: "high".into(),
            message: format!(
                "Function '{}' has a cyclomatic complexity of {}, exceeding the {} threshold",
                f.name, f.cyclomatic_complexity, KISS_COMPLEXITY_THRESHOLD
            ),
            location: f.location.clone(),
        })
        .collect()
}

fn dry_exact_duplicate(facts: &[FunctionFact]) -> Vec<Finding> {
    let mut by_sig: IndexMap<&str, Vec<usize>> = IndexMap::new();
    for (idx, fact) in facts.iter().enumerate() {
        if fact.statement_count < DRY_MIN_STATEMENTS {
            continue;
        }
        by_sig
            .entry(fact.normalized_body_signature.as_str())
            .or_default()
            .push(idx);
    }

    let mut findings = Vec::new();
    for group in by_sig.values() {
        if group.len() < 2 {
            continue;
        }
        for &idx in group {
            let fact = &facts[idx];
            let others: Vec<&str> = group
                .iter()
                .filter(|&&other_idx| other_idx != idx)
                .map(|&other_idx| facts[other_idx].name.as_str())
                .collect();
            findings.push(Finding {
                rule_id: "dry/exact-duplicate".into(),
                principle: "DRY".into(),
                severity: "warning".into(),
                confidence: "high".into(),
                message: format!(
                    "Function '{}' duplicates the body of: {}",
                    fact.name,
                    others.join(", ")
                ),
                location: fact.location.clone(),
            });
        }
    }
    findings
}

fn srp_class_method_count(facts: &[ClassFact]) -> Vec<Finding> {
    facts
        .iter()
        .filter(|f| f.method_ids.len() > SRP_CLASS_METHOD_THRESHOLD)
        .map(|f| Finding {
            rule_id: "srp/class-method-count".into(),
            principle: "SOLID".into(),
            severity: "warning".into(),
            confidence: "medium".into(),
            message: format!(
                "Class '{}' has {} methods, exceeding the {}-method threshold",
                f.name,
                f.method_ids.len(),
                SRP_CLASS_METHOD_THRESHOLD
            ),
            location: f.location.clone(),
        })
        .collect()
}

fn dip_direct_instantiation(facts: &[CallFact]) -> Vec<Finding> {
    let excluded: HashSet<&str> = EXCLUDED_CALLEES.iter().copied().collect();
    facts
        .iter()
        .filter(|f| f.is_new_expression && !excluded.contains(f.callee_expression.as_str()))
        .map(|f| Finding {
            rule_id: "dip/direct-instantiation".into(),
            principle: "SOLID".into(),
            severity: "info".into(),
            confidence: "medium".into(),
            message: format!(
                "Direct instantiation of '{}' inside a class method bypasses dependency injection",
                f.callee_expression
            ),
            location: f.location.clone(),
        })
        .collect()
}

fn yagni_unused_export(
    export_facts: &[ExportFact],
    import_facts: &[ImportFact],
    dynamic_import_facts: &[DynamicImportFact],
) -> Vec<Finding> {
    let mut imported_names: HashSet<&str> = HashSet::new();
    for imp in import_facts {
        for name in &imp.imported_names {
            imported_names.insert(name.as_str());
        }
    }
    for dyn_imp in dynamic_import_facts {
        imported_names.insert(dyn_imp.accessed_name.as_str());
    }

    export_facts
        .iter()
        .filter(|fact| {
            fact.kind != "default"
                && !fact
                    .framework_role
                    .as_ref()
                    .is_some_and(|r| FRAMEWORK_ENTRY_ROLES.contains(&r.role.as_str()))
                && !imported_names.contains(fact.name.as_str())
        })
        .map(|fact| Finding {
            rule_id: "yagni/unused-export".into(),
            principle: "YAGNI".into(),
            severity: "warning".into(),
            confidence: "medium".into(),
            message: format!(
                "Export '{}' is not imported anywhere in the analyzed set",
                fact.name
            ),
            location: fact.location.clone(),
        })
        .collect()
}

fn is_relative_specifier(source: &str) -> bool {
    source.starts_with('.') || source.starts_with('/')
}

fn strip_js_ts_ext(path_str: &str) -> &str {
    for ext in [".tsx", ".ts", ".jsx", ".js"] {
        if let Some(stripped) = path_str.strip_suffix(ext) {
            return stripped;
        }
    }
    path_str
}

fn resolve_re_export_source<'a>(
    interface_name: &str,
    import_source: &str,
    from_file: &str,
    export_facts: &'a [ExportFact],
) -> Option<&'a str> {
    let from_dir = Path::new(from_file)
        .parent()
        .unwrap_or_else(|| Path::new(""));
    let candidate = resolve_path_from(from_dir, import_source);
    let candidate_str = candidate.to_string_lossy();
    let candidate_no_ext = strip_js_ts_ext(&candidate_str);
    export_facts
        .iter()
        .find(|fact| {
            fact.name == interface_name
                && fact.source.is_some()
                && strip_js_ts_ext(&fact.file) == candidate_no_ext
        })
        .and_then(|fact| fact.source.as_deref())
}

fn is_external_interface(
    interface_name: &str,
    file: &str,
    import_facts: &[ImportFact],
    export_facts: &[ExportFact],
) -> bool {
    let Some(import_fact) = import_facts
        .iter()
        .find(|fact| fact.file == file && fact.imported_names.iter().any(|n| n == interface_name))
    else {
        return false;
    };
    if !is_relative_specifier(&import_fact.source) {
        return true;
    }
    resolve_re_export_source(interface_name, &import_fact.source, file, export_facts)
        .is_some_and(|src| !is_relative_specifier(src))
}

fn yagni_single_impl_interface(
    facts: &[ClassFact],
    import_facts: &[ImportFact],
    export_facts: &[ExportFact],
) -> Vec<Finding> {
    let mut implementers: IndexMap<&str, Vec<&ClassFact>> = IndexMap::new();
    for fact in facts {
        for iface in &fact.implements_interfaces {
            implementers.entry(iface.as_str()).or_default().push(fact);
        }
    }

    let mut findings = Vec::new();
    for (iface, group) in implementers {
        if group.len() != 1 {
            continue;
        }
        let fact = group[0];
        if is_external_interface(iface, &fact.file, import_facts, export_facts) {
            continue;
        }
        findings.push(Finding {
            rule_id: "yagni/single-impl-interface".into(),
            principle: "YAGNI".into(),
            severity: "info".into(),
            confidence: "low".into(),
            message: format!(
                "Interface '{}' has only one implementation: '{}'",
                iface, fact.name
            ),
            location: fact.location.clone(),
        });
    }
    findings
}
