use indexmap::IndexMap;

use crate::line_index::LineIndex;
use crate::types::{
    CallFact, ClassFact, ExportFact, FunctionFact, ImportFact, Location, ParsedFacts,
};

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

fn lex_go(src: &str) -> Vec<Tok> {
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
        if b == b'`' {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i] != b'`' {
                i += 1;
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
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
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
            if matches!(two, "&&" | "||" | ":=" | "==" | "!=" | "<=" | ">=" | "<-") {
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

fn find_matching_brace(toks: &[Tok], open_idx: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, tok) in toks.iter().enumerate().skip(open_idx) {
        if is_punct(Some(tok), "{") {
            depth += 1;
        } else if is_punct(Some(tok), "}") {
            depth -= 1;
            if depth == 0 {
                return Some(idx);
            }
        }
    }
    None
}

fn find_matching_paren(toks: &[Tok], open_idx: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, tok) in toks.iter().enumerate().skip(open_idx) {
        if is_punct(Some(tok), "(") {
            depth += 1;
        } else if is_punct(Some(tok), ")") {
            depth -= 1;
            if depth == 0 {
                return Some(idx);
            }
        }
    }
    None
}

pub fn parse_go_file(file: &str, source: &str, facts: &mut ParsedFacts) -> bool {
    let mut parser = tree_sitter::Parser::new();
    let language: tree_sitter::Language = tree_sitter_go::LANGUAGE.into();
    if parser.set_language(&language).is_err() {
        return false;
    }
    let Some(tree) = parser.parse(source, None) else {
        return false;
    };
    if tree.root_node().has_error() {
        return false;
    }

    let toks = lex_go(source);
    let line_index = LineIndex::new(source);
    let mut structs: IndexMap<String, (Location, Vec<String>)> = IndexMap::new();
    let mut is_main_pkg = false;

    collect_go_method_instantiations(
        tree.root_node(),
        source,
        file,
        &line_index,
        &mut facts.call_facts,
    );

    let mut i = 0;
    while i < toks.len() {
        if is_ident(toks.get(i), "package")
            && let Some(Tok {
                kind: TokKind::Ident(pkg),
                ..
            }) = toks.get(i + 1)
        {
            is_main_pkg = pkg == "main";
            i += 2;
            continue;
        }

        if is_ident(toks.get(i), "import") {
            if is_punct(toks.get(i + 1), "(")
                && let Some(close) = find_matching_paren(&toks, i + 1)
            {
                for t in &toks[i + 2..close] {
                    if t.kind == TokKind::StringLit {
                        let raw = source[t.start..t.end].trim_matches(['"', '`']);
                        let pkg_name = raw.rsplit('/').next().unwrap_or(raw).to_string();
                        facts.import_facts.push(ImportFact {
                            file: file.to_string(),
                            source: raw.to_string(),
                            imported_names: vec![pkg_name],
                        });
                    }
                }
                i = close + 1;
                continue;
            } else if let Some(t) = toks.get(i + 1)
                && t.kind == TokKind::StringLit
            {
                let raw = source[t.start..t.end].trim_matches(['"', '`']);
                let pkg_name = raw.rsplit('/').next().unwrap_or(raw).to_string();
                facts.import_facts.push(ImportFact {
                    file: file.to_string(),
                    source: raw.to_string(),
                    imported_names: vec![pkg_name],
                });
                i += 2;
                continue;
            }
        }

        if is_ident(toks.get(i), "type")
            && let Some(Tok {
                kind: TokKind::Ident(name),
                ..
            }) = toks.get(i + 1)
            && is_ident(toks.get(i + 2), "struct")
            && is_punct(toks.get(i + 3), "{")
            && let Some(close) = find_matching_brace(&toks, i + 3)
        {
            let loc =
                line_index.byte_range_to_location(source, toks[i].start, toks[close].end, file);
            structs
                .entry(name.clone())
                .or_insert_with(|| (loc.clone(), Vec::new()));
            if !is_main_pkg && name.as_bytes().first().is_some_and(u8::is_ascii_uppercase) {
                facts.export_facts.push(ExportFact {
                    file: file.to_string(),
                    name: name.clone(),
                    kind: "class".into(),
                    framework_role: None,
                    location: loc,
                    source: None,
                });
            }
            i = close + 1;
            continue;
        }

        if is_ident(toks.get(i), "func") {
            let fn_start = toks[i].start;
            let mut cursor = i + 1;
            let mut receiver_type: Option<String> = None;

            if is_punct(toks.get(cursor), "(")
                && let Some(close_recv) = find_matching_paren(&toks, cursor)
            {
                // Last identifier inside receiver is the receiver type
                for t in toks[cursor + 1..close_recv].iter().rev() {
                    if let TokKind::Ident(id) = &t.kind {
                        receiver_type = Some(id.clone());
                        break;
                    }
                }
                cursor = close_recv + 1;
            }

            if let Some(Tok {
                kind: TokKind::Ident(fn_name),
                ..
            }) = toks.get(cursor)
            {
                cursor += 1;
                // Find opening brace of function body
                let mut brace_idx = None;
                while cursor < toks.len() {
                    if is_punct(toks.get(cursor), "{") {
                        brace_idx = Some(cursor);
                        break;
                    }
                    if is_punct(toks.get(cursor), "(")
                        && let Some(p_end) = find_matching_paren(&toks, cursor)
                    {
                        cursor = p_end + 1;
                        continue;
                    }
                    cursor += 1;
                }
                if let Some(open_b) = brace_idx
                    && let Some(close_b) = find_matching_brace(&toks, open_b)
                {
                    let loc = line_index.byte_range_to_location(
                        source,
                        fn_start,
                        toks[close_b].end,
                        file,
                    );
                    let body_toks = &toks[open_b + 1..close_b];
                    let fact = analyze_go_body(fn_name, body_toks, loc.clone(), source, file);
                    if let Some(recv) = receiver_type {
                        let entry = structs
                            .entry(recv)
                            .or_insert_with(|| (loc.clone(), Vec::new()));
                        entry.1.push(fact.id.clone());
                    } else if !is_main_pkg
                        && fn_name
                            .as_bytes()
                            .first()
                            .is_some_and(u8::is_ascii_uppercase)
                    {
                        facts.export_facts.push(ExportFact {
                            file: file.to_string(),
                            name: fn_name.clone(),
                            kind: "function".into(),
                            framework_role: None,
                            location: loc,
                            source: None,
                        });
                    }
                    facts.function_facts.push(fact);
                    i = close_b + 1;
                    continue;
                }
            }
        }

        i += 1;
    }

    for (name, (location, method_ids)) in structs {
        facts.class_facts.push(ClassFact {
            file: file.to_string(),
            name,
            method_ids,
            implements_interfaces: Vec::new(),
            framework_role: None,
            location,
        });
    }

    let loc = line_index.line_count_zero_based_eof();
    facts.file_loc_map.insert(file.to_string(), loc);
    facts.total_loc += loc;
    true
}

fn analyze_go_body(
    name: &str,
    body_toks: &[Tok],
    location: Location,
    source: &str,
    file: &str,
) -> FunctionFact {
    let mut depth = 0usize;
    let mut max_depth = 0usize;
    let mut complexity = 1usize;
    let mut sig = Vec::new();
    let mut pending_control = false;
    let mut control_stack: Vec<bool> = Vec::new();

    for tok in body_toks {
        match &tok.kind {
            TokKind::Ident(id) => match id.as_str() {
                "if" | "for" | "switch" | "select" => {
                    pending_control = true;
                    if matches!(id.as_str(), "if" | "for") {
                        complexity += 1;
                    }
                    sig.push(format!("KW:{id}"));
                }
                "case" => {
                    complexity += 1;
                    sig.push("KW:case".into());
                }
                "return" | "defer" | "go" | "var" | "const" | "else" | "range" => {
                    sig.push(format!("KW:{id}"));
                }
                "true" | "false" => sig.push("LIT".into()),
                _ => sig.push("ID".into()),
            },
            TokKind::StringLit | TokKind::NumLit => sig.push("LIT".into()),
            TokKind::Punct(p) => {
                if p == "&&" || p == "||" {
                    complexity += 1;
                }
                if p == "{" {
                    control_stack.push(pending_control);
                    if pending_control {
                        depth += 1;
                        max_depth = max_depth.max(depth);
                        pending_control = false;
                    }
                } else if p == "}"
                    && let Some(was_ctrl) = control_stack.pop()
                    && was_ctrl
                {
                    depth = depth.saturating_sub(1);
                }
                sig.push(p.clone());
            }
        }
    }

    // Estimate top-level statements by counting non-empty lines at brace depth 0
    let body_text = if let (Some(first), Some(last)) = (body_toks.first(), body_toks.last()) {
        &source[first.start..last.end]
    } else {
        ""
    };
    let statement_count = body_text
        .lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with("//") && t != "{" && t != "}"
        })
        .count();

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

fn collect_go_method_instantiations(
    node: tree_sitter::Node<'_>,
    source: &str,
    file: &str,
    line_index: &LineIndex,
    out: &mut Vec<CallFact>,
) {
    if node.kind() == "method_declaration" {
        if let Some(body) = node.child_by_field_name("body") {
            collect_go_composite_literals(body, source, file, line_index, out);
        }
        return;
    }

    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_go_method_instantiations(child, source, file, line_index, out);
    }
}

fn collect_go_composite_literals(
    node: tree_sitter::Node<'_>,
    source: &str,
    file: &str,
    line_index: &LineIndex,
    out: &mut Vec<CallFact>,
) {
    if node.kind() == "composite_literal"
        && let Some(type_node) = node.child_by_field_name("type")
        && matches!(
            type_node.kind(),
            "type_identifier" | "generic_type" | "qualified_type"
        )
        && let Ok(type_name) = type_node.utf8_text(source.as_bytes())
    {
        out.push(CallFact {
            callee_expression: type_name.trim().to_string(),
            is_new_expression: true,
            location: line_index.byte_range_to_location(
                source,
                node.start_byte(),
                node.end_byte(),
                file,
            ),
        });
    }

    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_go_composite_literals(child, source, file, line_index, out);
    }
}
