use indexmap::IndexMap;
use proc_macro2::Span;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{BinOp, Block, Expr, ImplItem, Item, Type, UseTree, Visibility};

use crate::line_index::LineIndex;
use crate::types::{
    CallFact, ClassFact, ExportFact, FunctionFact, ImportFact, Location, ParsedFacts,
};

pub fn parse_rust_file(file: &str, source: &str, facts: &mut ParsedFacts) -> bool {
    let Ok(parsed) = syn::parse_file(source) else {
        return false;
    };
    let line_index = LineIndex::new(source);
    let file_name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let is_entry = matches!(file_name, "main.rs" | "lib.rs" | "mod.rs");

    let mut type_defs: IndexMap<String, (Location, Vec<String>, Vec<String>)> = IndexMap::new();

    for item in &parsed.items {
        match item {
            Item::Fn(f) => {
                let loc = span_loc(f.span(), file);
                let name = f.sig.ident.to_string();
                facts
                    .function_facts
                    .push(build_fn_fact(&name, &f.block, loc.clone(), file));
                if matches!(f.vis, Visibility::Public(_)) && !is_entry && name != "main" {
                    facts.export_facts.push(ExportFact {
                        file: file.to_string(),
                        name,
                        kind: "function".into(),
                        framework_role: None,
                        location: loc,
                        source: None,
                    });
                }
            }
            Item::Struct(s) => {
                let loc = span_loc(s.span(), file);
                let name = s.ident.to_string();
                type_defs
                    .entry(name.clone())
                    .or_insert_with(|| (loc.clone(), Vec::new(), Vec::new()));
                if matches!(s.vis, Visibility::Public(_)) && !is_entry {
                    facts.export_facts.push(ExportFact {
                        file: file.to_string(),
                        name,
                        kind: "class".into(),
                        framework_role: None,
                        location: loc,
                        source: None,
                    });
                }
            }
            Item::Enum(e) => {
                let loc = span_loc(e.span(), file);
                let name = e.ident.to_string();
                type_defs
                    .entry(name.clone())
                    .or_insert_with(|| (loc.clone(), Vec::new(), Vec::new()));
                if matches!(e.vis, Visibility::Public(_)) && !is_entry {
                    facts.export_facts.push(ExportFact {
                        file: file.to_string(),
                        name,
                        kind: "class".into(),
                        framework_role: None,
                        location: loc,
                        source: None,
                    });
                }
            }
            Item::Impl(imp) => {
                let Some(type_name) = extract_type_name(&imp.self_ty) else {
                    continue;
                };
                let entry = type_defs
                    .entry(type_name)
                    .or_insert_with(|| (span_loc(imp.span(), file), Vec::new(), Vec::new()));

                if let Some((_, trait_path, _)) = &imp.trait_
                    && let Some(seg) = trait_path.segments.last()
                {
                    let trait_name = seg.ident.to_string();
                    if !matches!(
                        trait_name.as_str(),
                        "Default"
                            | "Clone"
                            | "Copy"
                            | "Debug"
                            | "Display"
                            | "PartialEq"
                            | "Eq"
                            | "Hash"
                            | "From"
                            | "Into"
                            | "Drop"
                            | "Send"
                            | "Sync"
                    ) {
                        entry.2.push(trait_name);
                    }
                }

                for impl_item in &imp.items {
                    if let ImplItem::Fn(m) = impl_item {
                        let m_loc = span_loc(m.span(), file);
                        let m_name = m.sig.ident.to_string();
                        let fact = build_fn_fact(&m_name, &m.block, m_loc, file);
                        entry.1.push(fact.id.clone());
                        facts.function_facts.push(fact);
                        collect_new_calls(&m.block, file, &mut facts.call_facts);
                    }
                }
            }
            Item::Use(u) => {
                let mut names = Vec::new();
                collect_use_names(&u.tree, &mut names);
                if !names.is_empty() {
                    facts.import_facts.push(ImportFact {
                        file: file.to_string(),
                        source: use_root(&u.tree),
                        imported_names: names,
                    });
                }
            }
            _ => {}
        }
    }

    for (name, (location, method_ids, implements_interfaces)) in type_defs {
        facts.class_facts.push(ClassFact {
            file: file.to_string(),
            name,
            method_ids,
            implements_interfaces,
            framework_role: None,
            location,
        });
    }

    let loc = line_index.line_count_zero_based_eof();
    facts.file_loc_map.insert(file.to_string(), loc);
    facts.total_loc += loc;
    true
}

fn span_loc(span: Span, file: &str) -> Location {
    let start = span.start();
    let end = span.end();
    Location {
        file: file.to_string(),
        start_line: start.line,
        start_column: start.column + 1,
        end_line: end.line,
        end_column: end.column + 1,
    }
}

fn extract_type_name(ty: &Type) -> Option<String> {
    if let Type::Path(tp) = ty {
        tp.path.segments.last().map(|s| s.ident.to_string())
    } else {
        None
    }
}

fn use_root(tree: &UseTree) -> String {
    match tree {
        UseTree::Path(p) => p.ident.to_string(),
        UseTree::Name(n) => n.ident.to_string(),
        UseTree::Rename(r) => r.ident.to_string(),
        UseTree::Glob(_) => "*".into(),
        UseTree::Group(_) => String::new(),
    }
}

fn collect_use_names(tree: &UseTree, out: &mut Vec<String>) {
    match tree {
        UseTree::Path(p) => collect_use_names(&p.tree, out),
        UseTree::Name(n) => out.push(n.ident.to_string()),
        UseTree::Rename(r) => out.push(r.ident.to_string()),
        UseTree::Group(g) => {
            for item in &g.items {
                collect_use_names(item, out);
            }
        }
        UseTree::Glob(_) => {}
    }
}

fn build_fn_fact(name: &str, block: &Block, location: Location, file: &str) -> FunctionFact {
    struct Metrics {
        depth: usize,
        max_depth: usize,
        complexity: usize,
        sig: Vec<String>,
    }

    impl Metrics {
        fn enter(&mut self, f: impl FnOnce(&mut Self)) {
            self.depth += 1;
            self.max_depth = self.max_depth.max(self.depth);
            f(self);
            self.depth -= 1;
        }
    }

    impl<'ast> Visit<'ast> for Metrics {
        fn visit_expr(&mut self, expr: &'ast Expr) {
            match expr {
                Expr::Path(_) => {
                    self.sig.push("ID".into());
                    return;
                }
                Expr::Lit(_) => {
                    self.sig.push("LIT".into());
                    return;
                }
                Expr::If(e) => {
                    self.sig.push("IF".into());
                    self.complexity += 1;
                    self.enter(|s| visit::visit_expr_if(s, e));
                    return;
                }
                Expr::ForLoop(e) => {
                    self.sig.push("FOR".into());
                    self.complexity += 1;
                    self.enter(|s| visit::visit_expr_for_loop(s, e));
                    return;
                }
                Expr::While(e) => {
                    self.sig.push("WHILE".into());
                    self.complexity += 1;
                    self.enter(|s| visit::visit_expr_while(s, e));
                    return;
                }
                Expr::Loop(e) => {
                    self.sig.push("LOOP".into());
                    self.complexity += 1;
                    self.enter(|s| visit::visit_expr_loop(s, e));
                    return;
                }
                Expr::Match(e) => {
                    self.sig.push("MATCH".into());
                    self.enter(|s| visit::visit_expr_match(s, e));
                    return;
                }
                Expr::Binary(b) => {
                    self.sig
                        .push(format!("BIN:{:?}", std::mem::discriminant(&b.op)));
                    if matches!(b.op, BinOp::And(_) | BinOp::Or(_)) {
                        self.complexity += 1;
                    }
                }
                _ => self
                    .sig
                    .push(format!("E:{:?}", std::mem::discriminant(expr))),
            }
            visit::visit_expr(self, expr);
        }

        fn visit_arm(&mut self, arm: &'ast syn::Arm) {
            if !matches!(arm.pat, syn::Pat::Wild(_)) {
                self.complexity += 1;
            }
            visit::visit_arm(self, arm);
        }
    }

    let mut m = Metrics {
        depth: 0,
        max_depth: 0,
        complexity: 1,
        sig: Vec::new(),
    };
    m.visit_block(block);

    FunctionFact {
        id: format!("{file}:{}:{}", location.start_line, location.start_column),
        name: name.to_string(),
        loc: location.end_line - location.start_line + 1,
        nesting_depth: m.max_depth,
        cyclomatic_complexity: m.complexity,
        statement_count: block.stmts.len(),
        normalized_body_signature: m.sig.join("|"),
        framework_role: None,
        location,
    }
}

fn collect_new_calls(block: &Block, file: &str, out: &mut Vec<CallFact>) {
    struct NewFinder<'a> {
        file: &'a str,
        out: &'a mut Vec<CallFact>,
    }

    impl<'ast> Visit<'ast> for NewFinder<'_> {
        fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
            if let Expr::Path(ep) = call.func.as_ref() {
                let segs: Vec<String> = ep
                    .path
                    .segments
                    .iter()
                    .map(|s| s.ident.to_string())
                    .collect();
                if segs.len() >= 2
                    && segs.last().is_some_and(|s| s == "new")
                    && let Some(ty) = segs.get(segs.len() - 2)
                    && ty.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
                {
                    self.out.push(CallFact {
                        callee_expression: ty.clone(),
                        is_new_expression: true,
                        location: span_loc(call.span(), self.file),
                    });
                }
            }
            visit::visit_expr_call(self, call);
        }
    }

    let mut finder = NewFinder { file, out };
    finder.visit_block(block);
}
