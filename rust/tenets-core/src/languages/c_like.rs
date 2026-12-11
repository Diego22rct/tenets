use crate::line_index::LineIndex;
use crate::types::{
    CallFact, ClassFact, ExportFact, FunctionFact, ImportFact, Location, ParsedFacts,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CLikeFlavor {
    Java,
    CSharp,
    Dart,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokKind {
    Ident(String),
    StringLit,
    NumLit,
    Punct(String),
}

#[derive(Debug, Clone)]
struct Tok {
    kind: TokKind,
    start: usize,
    end: usize,
}

const CONTROL_KEYWORDS: &[&str] = &[
    "if",
    "else",
    "for",
    "foreach",
    "while",
    "do",
    "switch",
    "catch",
    "try",
    "finally",
    "synchronized",
    "lock",
    "using",
    "return",
    "throw",
    "new",
    "await",
    "yield",
    "class",
    "interface",
    "enum",
    "struct",
    "record",
    "namespace",
    "mixin",
    "extension",
];

const IGNORED_BASES: &[&str] = &[
    "Object",
    "Exception",
    "RuntimeException",
    "Throwable",
    "Error",
    "Attribute",
    "ControllerBase",
    "Controller",
    "StatelessWidget",
    "StatefulWidget",
    "State",
    "ChangeNotifier",
    "Equatable",
];

fn lex_c_like(src: &str, flavor: CLikeFlavor) -> Vec<Tok> {
    let bytes = src.as_bytes();
    let mut toks = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        // C# verbatim string @"..."
        if flavor == CLikeFlavor::CSharp && b == b'@' && i + 1 < bytes.len() && bytes[i + 1] == b'"'
        {
            let start = i;
            i += 2;
            while i < bytes.len() {
                if bytes[i] == b'"' {
                    if i + 1 < bytes.len() && bytes[i + 1] == b'"' {
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                i += 1;
            }
            toks.push(Tok {
                kind: TokKind::StringLit,
                start,
                end: i,
            });
            continue;
        }
        // Triple-quoted strings """...""" or '''...'''
        if (b == b'"' || b == b'\'')
            && i + 2 < bytes.len()
            && bytes[i + 1] == b
            && bytes[i + 2] == b
        {
            let start = i;
            i += 3;
            while i + 2 < bytes.len() && !(bytes[i] == b && bytes[i + 1] == b && bytes[i + 2] == b)
            {
                if bytes[i] == b'\\' {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            i = (i + 3).min(bytes.len());
            toks.push(Tok {
                kind: TokKind::StringLit,
                start,
                end: i,
            });
            continue;
        }
        if b == b'"' || b == b'\'' {
            let quote = b;
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i] != quote {
                if bytes[i] == b'\\' {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            i = (i + 1).min(bytes.len());
            toks.push(Tok {
                kind: TokKind::StringLit,
                start,
                end: i,
            });
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'_')
            {
                i += 1;
            }
            toks.push(Tok {
                kind: TokKind::NumLit,
                start,
                end: i,
            });
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' || b == b'$' {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'$')
            {
                i += 1;
            }
            toks.push(Tok {
                kind: TokKind::Ident(src[start..i].to_string()),
                start,
                end: i,
            });
            continue;
        }
        let start = i;
        if i + 1 < bytes.len() {
            let two = &src[i..i + 2];
            if matches!(
                two,
                "&&" | "||" | "==" | "!=" | "<=" | ">=" | "=>" | "??" | "?."
            ) {
                i += 2;
                toks.push(Tok {
                    kind: TokKind::Punct(two.to_string()),
                    start,
                    end: i,
                });
                continue;
            }
        }
        let ch_len = src[i..].chars().next().map_or(1, char::len_utf8);
        i += ch_len;
        toks.push(Tok {
            kind: TokKind::Punct(src[start..i].to_string()),
            start,
            end: i,
        });
    }
    toks
}

fn is_ident(tok: Option<&Tok>, expected: &str) -> bool {
    matches!(tok.map(|t| &t.kind), Some(TokKind::Ident(s)) if s == expected)
}

fn is_punct(tok: Option<&Tok>, expected: &str) -> bool {
    matches!(tok.map(|t| &t.kind), Some(TokKind::Punct(s)) if s == expected)
}

fn find_matching(toks: &[Tok], open_idx: usize, open: &str, close: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, tok) in toks.iter().enumerate().skip(open_idx) {
        if is_punct(Some(tok), open) {
            depth += 1;
        } else if is_punct(Some(tok), close) {
            depth -= 1;
            if depth == 0 {
                return Some(idx);
            }
        }
    }
    None
}

pub fn parse_c_like_file(
    file: &str,
    source: &str,
    flavor: CLikeFlavor,
    facts: &mut ParsedFacts,
) -> bool {
    let toks = lex_c_like(source, flavor);
    let line_index = LineIndex::new(source);

    parse_scope(
        &toks,
        0,
        toks.len(),
        source,
        file,
        flavor,
        &line_index,
        facts,
    );

    let loc = line_index.line_count_zero_based_eof();
    facts.file_loc_map.insert(file.to_string(), loc);
    facts.total_loc += loc;
    true
}

#[allow(clippy::too_many_arguments)]
fn parse_scope(
    toks: &[Tok],
    start: usize,
    end: usize,
    source: &str,
    file: &str,
    flavor: CLikeFlavor,
    line_index: &LineIndex,
    facts: &mut ParsedFacts,
) {
    let mut i = start;
    let mut pending_public = false;
    let mut has_entry_annotation = false;

    while i < end {
        // Java/Dart `@Annotation`
        if is_punct(toks.get(i), "@") {
            if let Some(Tok {
                kind: TokKind::Ident(ann),
                ..
            }) = toks.get(i + 1)
                && matches!(
                    ann.as_str(),
                    "Controller"
                        | "RestController"
                        | "Service"
                        | "Component"
                        | "Repository"
                        | "SpringBootApplication"
                )
            {
                has_entry_annotation = true;
            }
            i += 2;
            if i < end
                && is_punct(toks.get(i), "(")
                && let Some(close) = find_matching(toks, i, "(", ")")
            {
                i = close + 1;
            }
            continue;
        }
        // C# `[Attribute]`
        if flavor == CLikeFlavor::CSharp
            && is_punct(toks.get(i), "[")
            && let Some(close) = find_matching(toks, i, "[", "]")
        {
            for t in &toks[i + 1..close] {
                if let TokKind::Ident(ann) = &t.kind
                    && matches!(ann.as_str(), "ApiController" | "Controller" | "Route")
                {
                    has_entry_annotation = true;
                }
            }
            i = close + 1;
            continue;
        }

        // Imports
        if (flavor == CLikeFlavor::Java && is_ident(toks.get(i), "import"))
            || (flavor == CLikeFlavor::CSharp && is_ident(toks.get(i), "using"))
        {
            let mut j = i + 1;
            let mut parts = Vec::new();
            while j < end && !is_punct(toks.get(j), ";") && !is_punct(toks.get(j), "(") {
                if let TokKind::Ident(id) = &toks[j].kind
                    && id != "static"
                {
                    parts.push(id.clone());
                }
                j += 1;
            }
            if is_punct(toks.get(j), ";") && !parts.is_empty() {
                let last = parts.last().cloned().unwrap_or_default();
                facts.import_facts.push(ImportFact {
                    file: file.to_string(),
                    source: parts.join("."),
                    imported_names: vec![last],
                });
                i = j + 1;
                continue;
            }
        }
        if flavor == CLikeFlavor::Dart && is_ident(toks.get(i), "import") {
            if let Some(t) = toks.get(i + 1)
                && t.kind == TokKind::StringLit
            {
                let raw = source[t.start..t.end].trim_matches(['"', '\'']);
                let stem = raw
                    .rsplit('/')
                    .next()
                    .unwrap_or(raw)
                    .trim_end_matches(".dart")
                    .to_string();
                facts.import_facts.push(ImportFact {
                    file: file.to_string(),
                    source: raw.to_string(),
                    imported_names: vec![stem],
                });
            }
            while i < end && !is_punct(toks.get(i), ";") {
                i += 1;
            }
            i += 1;
            continue;
        }

        // C# namespace { ... }
        if flavor == CLikeFlavor::CSharp && is_ident(toks.get(i), "namespace") {
            let mut j = i + 1;
            while j < end && !is_punct(toks.get(j), "{") && !is_punct(toks.get(j), ";") {
                j += 1;
            }
            if j < end
                && is_punct(toks.get(j), "{")
                && let Some(close) = find_matching(toks, j, "{", "}")
            {
                parse_scope(toks, j + 1, close, source, file, flavor, line_index, facts);
                i = close + 1;
                continue;
            }
            i = j + 1;
            continue;
        }

        if is_ident(toks.get(i), "public") {
            pending_public = true;
            i += 1;
            continue;
        }

        // Class / Struct / Record
        if is_ident(toks.get(i), "class")
            || (flavor == CLikeFlavor::CSharp
                && (is_ident(toks.get(i), "struct") || is_ident(toks.get(i), "record")))
            || (flavor == CLikeFlavor::Java && is_ident(toks.get(i), "record"))
        {
            let class_start = toks[i].start;
            if let Some(Tok {
                kind: TokKind::Ident(class_name),
                ..
            }) = toks.get(i + 1)
            {
                let mut j = i + 2;
                let mut implements = Vec::new();
                let mut collecting_impls = false;
                while j < end && !is_punct(toks.get(j), "{") {
                    if is_ident(toks.get(j), "implements")
                        || (flavor == CLikeFlavor::CSharp && is_punct(toks.get(j), ":"))
                    {
                        collecting_impls = true;
                        j += 1;
                        continue;
                    }
                    if is_ident(toks.get(j), "where") || is_ident(toks.get(j), "with") {
                        collecting_impls = false;
                    }
                    if collecting_impls
                        && let TokKind::Ident(iface) = &toks[j].kind
                        && !IGNORED_BASES.contains(&iface.as_str())
                        && iface.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
                    {
                        implements.push(iface.clone());
                    }
                    if is_punct(toks.get(j), "<")
                        && let Some(gt) = find_matching(toks, j, "<", ">")
                    {
                        j = gt + 1;
                        continue;
                    }
                    j += 1;
                }
                if j < end
                    && is_punct(toks.get(j), "{")
                    && let Some(close) = find_matching(toks, j, "{", "}")
                {
                    let loc = line_index.byte_range_to_location(
                        source,
                        class_start,
                        toks[close].end,
                        file,
                    );
                    let method_ids = parse_class_body(
                        toks,
                        j + 1,
                        close,
                        class_name,
                        source,
                        file,
                        flavor,
                        line_index,
                        facts,
                    );
                    let is_exported = match flavor {
                        CLikeFlavor::Dart => !class_name.starts_with('_'),
                        CLikeFlavor::Java | CLikeFlavor::CSharp => pending_public,
                    };
                    if is_exported
                        && !has_entry_annotation
                        && !matches!(class_name.as_str(), "Main" | "Program" | "Application")
                    {
                        facts.export_facts.push(ExportFact {
                            file: file.to_string(),
                            name: class_name.clone(),
                            kind: "class".into(),
                            framework_role: None,
                            location: loc.clone(),
                            source: None,
                        });
                    }
                    facts.class_facts.push(ClassFact {
                        file: file.to_string(),
                        name: class_name.clone(),
                        method_ids,
                        implements_interfaces: implements,
                        framework_role: None,
                        location: loc,
                    });
                    pending_public = false;
                    has_entry_annotation = false;
                    i = close + 1;
                    continue;
                }
            }
        }

        // Skip interfaces / enums
        if is_ident(toks.get(i), "interface") || is_ident(toks.get(i), "enum") {
            let mut j = i + 1;
            while j < end && !is_punct(toks.get(j), "{") {
                j += 1;
            }
            if j < end
                && is_punct(toks.get(j), "{")
                && let Some(close) = find_matching(toks, j, "{", "}")
            {
                pending_public = false;
                has_entry_annotation = false;
                i = close + 1;
                continue;
            }
        }

        // Dart top-level functions: `name(...) [async] { ... }`
        if flavor == CLikeFlavor::Dart
            && let TokKind::Ident(fn_name) = &toks[i].kind
            && !CONTROL_KEYWORDS.contains(&fn_name.as_str())
            && is_punct(toks.get(i + 1), "(")
            && let Some(close_p) = find_matching(toks, i + 1, "(", ")")
        {
            let mut k = close_p + 1;
            if is_ident(toks.get(k), "async") || is_ident(toks.get(k), "sync") {
                k += 1;
                if is_punct(toks.get(k), "*") {
                    k += 1;
                }
            }
            if k < end
                && is_punct(toks.get(k), "{")
                && let Some(close_b) = find_matching(toks, k, "{", "}")
            {
                let loc = line_index.byte_range_to_location(
                    source,
                    toks[i].start,
                    toks[close_b].end,
                    file,
                );
                let fact = analyze_c_like_body(fn_name, &toks[k + 1..close_b], loc.clone(), file);
                facts.function_facts.push(fact);
                if !fn_name.starts_with('_') && fn_name != "main" {
                    facts.export_facts.push(ExportFact {
                        file: file.to_string(),
                        name: fn_name.clone(),
                        kind: "function".into(),
                        framework_role: None,
                        location: loc,
                        source: None,
                    });
                }
                i = close_b + 1;
                continue;
            }
        }

        if is_punct(toks.get(i), ";") {
            pending_public = false;
            has_entry_annotation = false;
        }
        i += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn parse_class_body(
    toks: &[Tok],
    start: usize,
    end: usize,
    class_name: &str,
    source: &str,
    file: &str,
    flavor: CLikeFlavor,
    line_index: &LineIndex,
    facts: &mut ParsedFacts,
) -> Vec<String> {
    let mut method_ids = Vec::new();
    let mut i = start;

    while i < end {
        if let TokKind::Ident(name) = &toks[i].kind
            && !CONTROL_KEYWORDS.contains(&name.as_str())
            && is_punct(toks.get(i + 1), "(")
            && let Some(close_p) = find_matching(toks, i + 1, "(", ")")
        {
            // Skip throws / async / base(...) / : super(...)
            let mut k = close_p + 1;
            while k < end
                && !is_punct(toks.get(k), "{")
                && !is_punct(toks.get(k), ";")
                && !is_punct(toks.get(k), "=>")
            {
                k += 1;
            }
            if k < end
                && is_punct(toks.get(k), "{")
                && let Some(close_b) = find_matching(toks, k, "{", "}")
            {
                let loc = line_index.byte_range_to_location(
                    source,
                    toks[i].start,
                    toks[close_b].end,
                    file,
                );
                let body_toks = &toks[k + 1..close_b];
                if name != class_name {
                    let fact = analyze_c_like_body(name, body_toks, loc, file);
                    method_ids.push(fact.id.clone());
                    facts.function_facts.push(fact);
                    collect_c_like_instantiations(
                        body_toks,
                        source,
                        file,
                        flavor,
                        line_index,
                        &mut facts.call_facts,
                    );
                }
                i = close_b + 1;
                continue;
            }
        }
        i += 1;
    }
    method_ids
}

fn analyze_c_like_body(
    name: &str,
    body_toks: &[Tok],
    location: Location,
    file: &str,
) -> FunctionFact {
    let mut depth = 0usize;
    let mut max_depth = 0usize;
    let mut complexity = 1usize;
    let mut statement_count = 0usize;
    let mut brace_depth = 0usize;
    let mut pending_control = false;
    let mut control_stack: Vec<bool> = Vec::new();
    let mut sig = Vec::new();

    for tok in body_toks {
        match &tok.kind {
            TokKind::Ident(id) => match id.as_str() {
                "if" | "for" | "foreach" | "while" | "do" | "switch" | "catch" => {
                    pending_control = true;
                    if brace_depth == 0 {
                        statement_count += 1;
                    }
                    if id != "switch" {
                        complexity += 1;
                    }
                    sig.push(format!("KW:{id}"));
                }
                "case" => {
                    complexity += 1;
                    sig.push("KW:case".into());
                }
                "return" | "throw" | "new" | "var" | "final" | "const" | "else" | "try" => {
                    sig.push(format!("KW:{id}"));
                }
                "true" | "false" => sig.push("LIT".into()),
                _ => sig.push("ID".into()),
            },
            TokKind::StringLit | TokKind::NumLit => sig.push("LIT".into()),
            TokKind::Punct(p) => {
                if p == "&&" || p == "||" || p == "?" {
                    complexity += 1;
                }
                if p == ";" && brace_depth == 0 {
                    statement_count += 1;
                }
                if p == "{" {
                    brace_depth += 1;
                    control_stack.push(pending_control);
                    if pending_control {
                        depth += 1;
                        max_depth = max_depth.max(depth);
                        pending_control = false;
                    }
                } else if p == "}" {
                    brace_depth = brace_depth.saturating_sub(1);
                    if let Some(was_ctrl) = control_stack.pop()
                        && was_ctrl
                    {
                        depth = depth.saturating_sub(1);
                    }
                }
                sig.push(p.clone());
            }
        }
    }

    FunctionFact {
        id: format!("{file}:{}:{}", location.start_line, location.start_column),
        name: name.to_string(),
        loc: location.end_line - location.start_line + 1,
        nesting_depth: max_depth,
        cyclomatic_complexity: complexity,
        statement_count,
        normalized_body_signature: sig.join("|"),
        framework_role: None,
        location,
    }
}

fn collect_c_like_instantiations(
    body_toks: &[Tok],
    source: &str,
    file: &str,
    flavor: CLikeFlavor,
    line_index: &LineIndex,
    out: &mut Vec<CallFact>,
) {
    let mut i = 0;
    while i < body_toks.len() {
        if is_ident(body_toks.get(i), "new")
            && let Some(Tok {
                kind: TokKind::Ident(ty),
                ..
            }) = body_toks.get(i + 1)
        {
            out.push(CallFact {
                callee_expression: ty.clone(),
                is_new_expression: true,
                location: line_index.byte_range_to_location(
                    source,
                    body_toks[i].start,
                    body_toks[i + 1].end,
                    file,
                ),
            });
            i += 2;
            continue;
        }
        // Dart allows omitting `new`: `final client = HttpClient();`
        if flavor == CLikeFlavor::Dart
            && let TokKind::Ident(ty) = &body_toks[i].kind
            && ty.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
            && is_punct(body_toks.get(i + 1), "(")
            && !is_punct(body_toks.get(i.saturating_sub(1)), ".")
        {
            out.push(CallFact {
                callee_expression: ty.clone(),
                is_new_expression: true,
                location: line_index.byte_range_to_location(
                    source,
                    body_toks[i].start,
                    body_toks[i + 1].end,
                    file,
                ),
            });
        }
        i += 1;
    }
}
