use rustpython_parser::ast::{self, Expr, Mod, Ranged, Stmt};
use rustpython_parser::{Mode, parse};

use crate::line_index::LineIndex;
use crate::types::{CallFact, ClassFact, ExportFact, FunctionFact, ImportFact, ParsedFacts};

const IGNORED_BASES: &[&str] = &["object", "ABC", "Protocol", "Exception", "BaseException"];

pub fn parse_python_file(file: &str, source: &str, facts: &mut ParsedFacts) -> bool {
    let Ok(Mod::Module(module)) = parse(source, Mode::Module, file) else {
        return false;
    };
    let line_index = LineIndex::new(source);
    let file_name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let is_entry = matches!(
        file_name,
        "__init__.py" | "__main__.py" | "main.py" | "app.py" | "manage.py" | "wsgi.py" | "asgi.py"
    );

    for stmt in &module.body {
        collect_stmt(stmt, source, file, &line_index, facts, true, is_entry);
    }

    let loc = line_index.line_count_zero_based_eof();
    facts.file_loc_map.insert(file.to_string(), loc);
    facts.total_loc += loc;
    true
}

fn collect_stmt(
    stmt: &Stmt,
    source: &str,
    file: &str,
    line_index: &LineIndex,
    facts: &mut ParsedFacts,
    is_top_level: bool,
    is_entry: bool,
) {
    match stmt {
        Stmt::FunctionDef(f) => {
            let loc = range_loc(line_index, source, f.range(), file);
            let fact = build_fn_fact(f.name.as_str(), &f.body, loc.clone(), file);
            facts.function_facts.push(fact);
            if is_top_level
                && !is_entry
                && !f.name.starts_with('_')
                && !has_route_decorator(&f.decorator_list)
            {
                facts.export_facts.push(ExportFact {
                    file: file.to_string(),
                    name: f.name.to_string(),
                    kind: "function".into(),
                    framework_role: None,
                    location: loc,
                    source: None,
                });
            }
        }
        Stmt::AsyncFunctionDef(f) => {
            let loc = range_loc(line_index, source, f.range(), file);
            let fact = build_fn_fact(f.name.as_str(), &f.body, loc.clone(), file);
            facts.function_facts.push(fact);
            if is_top_level
                && !is_entry
                && !f.name.starts_with('_')
                && !has_route_decorator(&f.decorator_list)
            {
                facts.export_facts.push(ExportFact {
                    file: file.to_string(),
                    name: f.name.to_string(),
                    kind: "function".into(),
                    framework_role: None,
                    location: loc,
                    source: None,
                });
            }
        }
        Stmt::ClassDef(c) => {
            let loc = range_loc(line_index, source, c.range(), file);
            let mut method_ids = Vec::new();
            for member in &c.body {
                match member {
                    Stmt::FunctionDef(m) => {
                        let m_loc = range_loc(line_index, source, m.range(), file);
                        let m_fact = build_fn_fact(m.name.as_str(), &m.body, m_loc, file);
                        if !m.name.starts_with("__") || !m.name.ends_with("__") {
                            method_ids.push(m_fact.id.clone());
                        }
                        facts.function_facts.push(m_fact);
                        collect_instantiations(
                            &m.body,
                            source,
                            file,
                            line_index,
                            &mut facts.call_facts,
                        );
                    }
                    Stmt::AsyncFunctionDef(m) => {
                        let m_loc = range_loc(line_index, source, m.range(), file);
                        let m_fact = build_fn_fact(m.name.as_str(), &m.body, m_loc, file);
                        if !m.name.starts_with("__") || !m.name.ends_with("__") {
                            method_ids.push(m_fact.id.clone());
                        }
                        facts.function_facts.push(m_fact);
                        collect_instantiations(
                            &m.body,
                            source,
                            file,
                            line_index,
                            &mut facts.call_facts,
                        );
                    }
                    _ => {}
                }
            }
            let implements_interfaces: Vec<String> = c
                .bases
                .iter()
                .filter_map(expr_name)
                .filter(|b| !IGNORED_BASES.contains(&b.as_str()))
                .collect();

            facts.class_facts.push(ClassFact {
                file: file.to_string(),
                name: c.name.to_string(),
                method_ids,
                implements_interfaces,
                framework_role: None,
                location: loc.clone(),
            });
            if is_top_level && !is_entry && !c.name.starts_with('_') {
                facts.export_facts.push(ExportFact {
                    file: file.to_string(),
                    name: c.name.to_string(),
                    kind: "class".into(),
                    framework_role: None,
                    location: loc,
                    source: None,
                });
            }
        }
        Stmt::Import(imp) => {
            for alias in &imp.names {
                let name = alias
                    .asname
                    .as_ref()
                    .map_or_else(|| alias.name.to_string(), ToString::to_string);
                facts.import_facts.push(ImportFact {
                    file: file.to_string(),
                    source: alias.name.to_string(),
                    imported_names: vec![name],
                });
            }
        }
        Stmt::ImportFrom(imp) => {
            let mod_name = imp
                .module
                .as_ref()
                .map_or_else(String::new, ToString::to_string);
            let prefix = ".".repeat(imp.level.map_or(0, |l| l.to_usize()));
            let src = format!("{prefix}{mod_name}");
            let imported_names: Vec<String> =
                imp.names.iter().map(|a| a.name.to_string()).collect();
            facts.import_facts.push(ImportFact {
                file: file.to_string(),
                source: src,
                imported_names,
            });
        }
        _ => {}
    }
}

fn has_route_decorator(decorators: &[Expr]) -> bool {
    decorators.iter().any(|d| {
        let name = match d {
            Expr::Call(c) => expr_name(&c.func),
            other => expr_name(other),
        };
        name.is_some_and(|n| {
            let lower = n.to_ascii_lowercase();
            lower.contains("route")
                || lower.ends_with(".get")
                || lower.ends_with(".post")
                || lower.ends_with(".put")
                || lower.ends_with(".delete")
                || lower.ends_with(".patch")
                || lower.contains("command")
                || lower.contains("fixture")
        })
    })
}

fn expr_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Name(n) => Some(n.id.to_string()),
        Expr::Attribute(a) => expr_name(&a.value).map(|v| format!("{v}.{}", a.attr)),
        _ => None,
    }
}

fn range_loc(
    line_index: &LineIndex,
    source: &str,
    range: rustpython_parser::text_size::TextRange,
    file: &str,
) -> crate::types::Location {
    line_index.byte_range_to_location(
        source,
        usize::from(range.start()),
        usize::from(range.end()),
        file,
    )
}

fn build_fn_fact(
    name: &str,
    body: &[Stmt],
    location: crate::types::Location,
    file: &str,
) -> FunctionFact {
    let mut max_depth = 0;
    let mut complexity = 1;
    let mut sig_parts = Vec::new();
    for s in body {
        walk_stmt_metrics(s, 0, &mut max_depth, &mut complexity, &mut sig_parts);
    }
    FunctionFact {
        id: format!("{file}:{}:{}", location.start_line, location.start_column),
        name: name.to_string(),
        loc: location.end_line - location.start_line + 1,
        nesting_depth: max_depth,
        cyclomatic_complexity: complexity,
        statement_count: body.len(),
        normalized_body_signature: sig_parts.join("|"),
        framework_role: None,
        location,
    }
}

fn walk_stmt_metrics(
    stmt: &Stmt,
    depth: usize,
    max_depth: &mut usize,
    complexity: &mut usize,
    sig: &mut Vec<String>,
) {
    sig.push(format!("S:{:?}", std::mem::discriminant(stmt)));
    match stmt {
        Stmt::If(s) => {
            let next = depth + 1;
            *max_depth = (*max_depth).max(next);
            *complexity += 1;
            walk_expr_metrics(&s.test, complexity, sig);
            for b in &s.body {
                walk_stmt_metrics(b, next, max_depth, complexity, sig);
            }
            for b in &s.orelse {
                walk_stmt_metrics(b, next, max_depth, complexity, sig);
            }
        }
        Stmt::For(s) => {
            let next = depth + 1;
            *max_depth = (*max_depth).max(next);
            *complexity += 1;
            walk_expr_metrics(&s.iter, complexity, sig);
            for b in &s.body {
                walk_stmt_metrics(b, next, max_depth, complexity, sig);
            }
            for b in &s.orelse {
                walk_stmt_metrics(b, next, max_depth, complexity, sig);
            }
        }
        Stmt::AsyncFor(s) => {
            let next = depth + 1;
            *max_depth = (*max_depth).max(next);
            *complexity += 1;
            walk_expr_metrics(&s.iter, complexity, sig);
            for b in &s.body {
                walk_stmt_metrics(b, next, max_depth, complexity, sig);
            }
        }
        Stmt::While(s) => {
            let next = depth + 1;
            *max_depth = (*max_depth).max(next);
            *complexity += 1;
            walk_expr_metrics(&s.test, complexity, sig);
            for b in &s.body {
                walk_stmt_metrics(b, next, max_depth, complexity, sig);
            }
        }
        Stmt::With(s) => {
            let next = depth + 1;
            *max_depth = (*max_depth).max(next);
            for b in &s.body {
                walk_stmt_metrics(b, next, max_depth, complexity, sig);
            }
        }
        Stmt::AsyncWith(s) => {
            let next = depth + 1;
            *max_depth = (*max_depth).max(next);
            for b in &s.body {
                walk_stmt_metrics(b, next, max_depth, complexity, sig);
            }
        }
        Stmt::Try(s) => {
            for b in &s.body {
                walk_stmt_metrics(b, depth, max_depth, complexity, sig);
            }
            for h in &s.handlers {
                let next = depth + 1;
                *max_depth = (*max_depth).max(next);
                *complexity += 1;
                let ast::ExceptHandler::ExceptHandler(eh) = h;
                for b in &eh.body {
                    walk_stmt_metrics(b, next, max_depth, complexity, sig);
                }
            }
            for b in &s.orelse {
                walk_stmt_metrics(b, depth, max_depth, complexity, sig);
            }
            for b in &s.finalbody {
                walk_stmt_metrics(b, depth, max_depth, complexity, sig);
            }
        }
        Stmt::Match(s) => {
            let next = depth + 1;
            *max_depth = (*max_depth).max(next);
            for case in &s.cases {
                *complexity += 1;
                for b in &case.body {
                    walk_stmt_metrics(b, next, max_depth, complexity, sig);
                }
            }
        }
        Stmt::Assign(s) => {
            sig.push("ASN".into());
            walk_expr_metrics(&s.value, complexity, sig);
        }
        Stmt::AugAssign(s) => {
            sig.push(format!("AUG:{:?}", s.op));
            walk_expr_metrics(&s.value, complexity, sig);
        }
        Stmt::AnnAssign(s) => {
            sig.push("ANN".into());
            if let Some(v) = &s.value {
                walk_expr_metrics(v, complexity, sig);
            }
        }
        Stmt::Return(s) => {
            if let Some(v) = &s.value {
                walk_expr_metrics(v, complexity, sig);
            }
        }
        Stmt::Expr(s) => walk_expr_metrics(&s.value, complexity, sig),
        _ => {}
    }
}

fn walk_expr_metrics(expr: &Expr, complexity: &mut usize, sig: &mut Vec<String>) {
    match expr {
        Expr::Name(_) => sig.push("ID".into()),
        Expr::Constant(_) => sig.push("LIT".into()),
        Expr::BinOp(b) => {
            sig.push(format!("BIN:{:?}", b.op));
            walk_expr_metrics(&b.left, complexity, sig);
            walk_expr_metrics(&b.right, complexity, sig);
        }
        Expr::UnaryOp(u) => {
            sig.push(format!("UN:{:?}", u.op));
            walk_expr_metrics(&u.operand, complexity, sig);
        }
        Expr::BoolOp(b) => {
            sig.push(format!("BOOL:{:?}", b.op));
            *complexity += b.values.len().saturating_sub(1);
            for v in &b.values {
                walk_expr_metrics(v, complexity, sig);
            }
        }
        Expr::Compare(c) => {
            sig.push(format!("CMP:{:?}", c.ops));
            walk_expr_metrics(&c.left, complexity, sig);
            for v in &c.comparators {
                walk_expr_metrics(v, complexity, sig);
            }
        }
        Expr::IfExp(i) => {
            sig.push("IFEXP".into());
            *complexity += 1;
            walk_expr_metrics(&i.test, complexity, sig);
            walk_expr_metrics(&i.body, complexity, sig);
            walk_expr_metrics(&i.orelse, complexity, sig);
        }
        Expr::Call(c) => {
            sig.push("CALL".into());
            walk_expr_metrics(&c.func, complexity, sig);
            for a in &c.args {
                walk_expr_metrics(a, complexity, sig);
            }
        }
        Expr::Attribute(a) => {
            sig.push("ATTR".into());
            walk_expr_metrics(&a.value, complexity, sig);
        }
        _ => sig.push(format!("E:{:?}", std::mem::discriminant(expr))),
    }
}

fn collect_instantiations(
    body: &[Stmt],
    source: &str,
    file: &str,
    line_index: &LineIndex,
    out: &mut Vec<CallFact>,
) {
    for stmt in body {
        match stmt {
            Stmt::Assign(s) => collect_expr_instantiations(&s.value, source, file, line_index, out),
            Stmt::AnnAssign(s) => {
                if let Some(v) = &s.value {
                    collect_expr_instantiations(v, source, file, line_index, out);
                }
            }
            Stmt::Return(s) => {
                if let Some(v) = &s.value {
                    collect_expr_instantiations(v, source, file, line_index, out);
                }
            }
            Stmt::Expr(s) => collect_expr_instantiations(&s.value, source, file, line_index, out),
            Stmt::If(s) => {
                collect_instantiations(&s.body, source, file, line_index, out);
                collect_instantiations(&s.orelse, source, file, line_index, out);
            }
            Stmt::For(s) => collect_instantiations(&s.body, source, file, line_index, out),
            Stmt::While(s) => collect_instantiations(&s.body, source, file, line_index, out),
            Stmt::With(s) => collect_instantiations(&s.body, source, file, line_index, out),
            Stmt::Try(s) => {
                collect_instantiations(&s.body, source, file, line_index, out);
                for h in &s.handlers {
                    let ast::ExceptHandler::ExceptHandler(eh) = h;
                    collect_instantiations(&eh.body, source, file, line_index, out);
                }
            }
            _ => {}
        }
    }
}

fn collect_expr_instantiations(
    expr: &Expr,
    source: &str,
    file: &str,
    line_index: &LineIndex,
    out: &mut Vec<CallFact>,
) {
    if let Expr::Call(c) = expr {
        if let Expr::Name(n) = c.func.as_ref()
            && n.id.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
        {
            out.push(CallFact {
                callee_expression: n.id.to_string(),
                is_new_expression: true,
                location: range_loc(line_index, source, c.range(), file),
            });
        }
        for a in &c.args {
            collect_expr_instantiations(a, source, file, line_index, out);
        }
    }
}
