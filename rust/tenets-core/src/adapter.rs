use std::fs;
use std::path::{Component, Path, PathBuf};

use ignore::gitignore::GitignoreBuilder;
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    ArrowFunctionBody, AssignmentExpression, BinaryExpression, BindingPattern, CallExpression,
    Class, ClassElement, ClassType, Declaration, Decorator, ExportDeclaration,
    ExportDefaultDeclaration, ExportDefaultDeclarationKind, ExportFromDeclaration, Expression,
    Function, FunctionBody, FunctionType, ImportDeclaration, ImportDeclarationSpecifier,
    ImportOrExportKind, LogicalExpression, LogicalOperator, MethodDefinitionKind, PropertyKey,
    Statement, StaticMemberExpression, UnaryExpression, UpdateExpression, VariableDeclaration,
    VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::{ParseOptions, Parser};
use oxc_span::{GetSpan, SourceType, Span};

use super::types::{
    CallFact, ClassFact, DynamicImportFact, ExportFact, Framework, FrameworkRole, FunctionFact,
    ImportFact, Location, ParsedFacts,
};

const EXCLUDED_DIRECTORY_NAMES: &[&str] = &[
    "node_modules",
    ".git",
    "dist",
    "build",
    "out",
    ".next",
    ".turbo",
    "coverage",
    ".vercel",
    ".cache",
    "target",
    "__pycache__",
    ".venv",
    "venv",
    "bin",
    "obj",
    ".dart_tool",
    "vendor",
];

pub fn is_source_file_name(name: &str) -> bool {
    crate::languages::is_supported_source_file(name)
}

/// Normalize a path like Node's `path.resolve`: absolute without `\\?\` verbatim prefix.
pub fn resolve_path(input: &str) -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    resolve_path_from(&cwd, input)
}

pub fn resolve_path_from(base: &Path, input: &str) -> PathBuf {
    let joined = if input.is_empty() {
        base.to_path_buf()
    } else {
        let p = Path::new(input);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            base.join(p)
        }
    };
    normalize_path(&joined)
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn find_project_root(target_path: &str) -> String {
    let resolved = resolve_path(target_path);
    let mut current_dir = if resolved.is_dir() {
        resolved
    } else {
        resolved.parent().map(Path::to_path_buf).unwrap_or(resolved)
    };
    let fallback = current_dir.clone();

    loop {
        if current_dir.join("package.json").exists()
            || current_dir.join("tsconfig.json").exists()
            || current_dir.join("pyproject.toml").exists()
            || current_dir.join("Cargo.toml").exists()
            || current_dir.join("go.mod").exists()
            || current_dir.join("pom.xml").exists()
            || current_dir.join("build.gradle").exists()
            || current_dir.join("pubspec.yaml").exists()
            || current_dir.join(".git").exists()
        {
            return current_dir.to_string_lossy().into_owned();
        }
        let Some(parent) = current_dir.parent().map(Path::to_path_buf) else {
            break;
        };
        if parent == current_dir {
            break;
        }
        current_dir = parent;
    }

    fallback.to_string_lossy().into_owned()
}

pub fn find_source_files(root_path: &str) -> Result<Vec<String>, String> {
    let resolved = resolve_path(root_path);
    let meta = fs::metadata(&resolved).map_err(|_| {
        format!(
            "Error: ENOENT: no such file or directory, stat '{}'",
            resolved.display()
        )
    })?;

    if meta.is_file() {
        let s = resolved.to_string_lossy().into_owned();
        return Ok(if is_source_file_name(&s) {
            vec![s]
        } else {
            Vec::new()
        });
    }

    let mut candidates = Vec::new();
    walk_directory(&resolved, &mut candidates);

    let gitignore_path = resolved.join(".gitignore");
    if !gitignore_path.exists() {
        return Ok(candidates);
    }

    let mut builder = GitignoreBuilder::new(&resolved);
    builder.add(&gitignore_path);
    let Ok(matcher) = builder.build() else {
        return Ok(candidates);
    };

    Ok(candidates
        .into_iter()
        .filter(|file| !matcher.matched_path_or_any_parents(file, false).is_ignore())
        .collect())
}

fn walk_directory(dir_path: &Path, results: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir_path) else {
        return;
    };

    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if EXCLUDED_DIRECTORY_NAMES.contains(&name_str.as_ref()) {
            continue;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        let entry_path = entry.path();
        if ft.is_dir() {
            walk_directory(&entry_path, results);
        } else if ft.is_file() && is_source_file_name(&name_str) {
            results.push(entry_path.to_string_lossy().into_owned());
        }
    }
}

struct LineIndex {
    line_starts: Vec<usize>,
}

impl LineIndex {
    fn new(source: &str) -> Self {
        let mut line_starts = vec![0usize];
        let bytes = source.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'\r' => {
                    if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                        i += 2;
                    } else {
                        i += 1;
                    }
                    line_starts.push(i);
                }
                b'\n' => {
                    i += 1;
                    line_starts.push(i);
                }
                _ => i += 1,
            }
        }
        Self { line_starts }
    }

    fn line_count_zero_based_eof(&self) -> usize {
        self.line_starts.len().saturating_sub(1)
    }

    fn line_col(&self, source: &str, offset: u32) -> (usize, usize) {
        let off = (offset as usize).min(source.len());
        let idx = match self.line_starts.binary_search(&off) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        let line_start = self.line_starts[idx];
        let slice = &source[line_start..off];
        let col = if slice.is_ascii() {
            slice.len() + 1
        } else {
            slice.encode_utf16().count() + 1
        };
        (idx + 1, col)
    }

    fn span_to_location(&self, source: &str, span: Span, file: &str) -> Location {
        let (start_line, start_column) = self.line_col(source, span.start);
        let (end_line, end_column) = self.line_col(source, span.end);
        Location {
            file: file.to_string(),
            start_line,
            start_column,
            end_line,
            end_column,
        }
    }
}

pub fn parse_files(files: &[String]) -> ParsedFacts {
    let mut facts = ParsedFacts::default();

    for file in files {
        let Some(adapter) = crate::languages::adapter_for_file(file) else {
            continue;
        };
        let Ok(source) = fs::read_to_string(file) else {
            facts.skipped_files.push(file.clone());
            continue;
        };

        if !adapter.parse_file(file, &source, &mut facts) {
            facts.skipped_files.push(file.clone());
        }
    }

    facts
}

pub fn parse_ts_js_file(file: &str, source: &str, facts: &mut ParsedFacts) -> bool {
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(Path::new(file)).unwrap_or_else(|_| SourceType::ts());
    let ret = Parser::new(&allocator, source, source_type)
        .with_options(ParseOptions {
            preserve_parens: true,
            ..ParseOptions::default()
        })
        .parse();

    let line_index = LineIndex::new(source);
    let mut collector = FileCollector {
        source,
        file,
        line_index: &line_index,
        facts,
        export_ctx: None,
    };
    collector.visit_program(&ret.program);

    let loc = line_index.line_count_zero_based_eof();
    facts.file_loc_map.insert(file.to_string(), loc);
    facts.total_loc += loc;
    true
}

#[derive(Clone, Copy)]
enum ExportCtx {
    Named(Span),
    Default(Span),
}

struct FileCollector<'a, 'f> {
    source: &'a str,
    file: &'a str,
    line_index: &'a LineIndex,
    facts: &'f mut ParsedFacts,
    export_ctx: Option<ExportCtx>,
}

impl<'a> FileCollector<'a, '_> {
    fn loc(&self, span: Span) -> Location {
        self.line_index
            .span_to_location(self.source, span, self.file)
    }

    fn slice(&self, span: Span) -> &'a str {
        let start = (span.start as usize).min(self.source.len());
        let end = (span.end as usize).min(self.source.len());
        &self.source[start..end]
    }

    fn collect_function_decl(&mut self, func: &Function<'a>, export_ctx: Option<ExportCtx>) {
        if func.body.is_none() {
            return;
        }
        let span = match export_ctx {
            Some(ExportCtx::Named(s) | ExportCtx::Default(s)) => {
                Span::new(s.start.min(func.span.start), func.span.end)
            }
            None => func.span,
        };
        let role = detect_framework_role(self.source, self.file, &[], None, None);
        let name = func
            .id
            .as_ref()
            .map(|id| id.name.as_str())
            .unwrap_or("<anonymous>");
        let Some(body) = func.body.as_deref() else {
            return;
        };
        self.facts.function_facts.push(build_function_fact(
            self.line_index,
            self.source,
            self.file,
            span,
            name,
            body,
            role.clone(),
        ));
        if let Some(ctx) = export_ctx {
            let location = self.loc(span);
            let kind = match ctx {
                ExportCtx::Default(_) => "default",
                ExportCtx::Named(_) => "function",
            };
            self.facts.export_facts.push(ExportFact {
                file: self.file.to_string(),
                name: name.to_string(),
                kind: kind.to_string(),
                framework_role: role,
                location,
                source: None,
            });
        }
    }

    fn collect_class_decl(&mut self, class: &Class<'a>, export_ctx: Option<ExportCtx>) {
        let dec_start = class.decorators.first().map(|d| d.span.start);
        let base_start = match export_ctx {
            Some(ExportCtx::Named(s) | ExportCtx::Default(s)) => s.start.min(class.span.start),
            None => class.span.start,
        };
        let start = dec_start.map_or(base_start, |d| d.min(base_start));
        let span = Span::new(start, class.span.end);

        let role = detect_framework_role(self.source, self.file, &class.decorators, None, None);
        let mut method_ids = Vec::new();

        for element in &class.body.body {
            let ClassElement::MethodDefinition(method) = element else {
                continue;
            };
            if method.kind != MethodDefinitionKind::Method {
                continue;
            }
            let Some(body) = method.value.body.as_deref() else {
                continue;
            };
            let m_role =
                detect_framework_role(self.source, self.file, &method.decorators, None, None);
            let m_name = self.slice(method.key.span());
            let m_span = method.decorators.first().map_or(method.span, |d| {
                Span::new(d.span.start.min(method.span.start), method.span.end)
            });
            let fact = build_function_fact(
                self.line_index,
                self.source,
                self.file,
                m_span,
                m_name,
                body,
                m_role,
            );
            method_ids.push(fact.id.clone());
            self.facts.function_facts.push(fact);
            collect_new_calls(
                body,
                self.source,
                self.file,
                self.line_index,
                &mut self.facts.call_facts,
            );
        }

        let implements_interfaces: Vec<String> = class
            .implements
            .iter()
            .map(|imp| self.slice(imp.expression.span()).to_string())
            .collect();

        let location = self.loc(span);
        let name = class
            .id
            .as_ref()
            .map(|id| id.name.as_str())
            .unwrap_or("<anonymous>")
            .to_string();

        self.facts.class_facts.push(ClassFact {
            file: self.file.to_string(),
            name: name.clone(),
            method_ids,
            implements_interfaces,
            framework_role: role.clone(),
            location: location.clone(),
        });

        if let Some(ctx) = export_ctx {
            let kind = match ctx {
                ExportCtx::Default(_) => "default",
                ExportCtx::Named(_) => "class",
            };
            self.facts.export_facts.push(ExportFact {
                file: self.file.to_string(),
                name,
                kind: kind.to_string(),
                framework_role: role,
                location,
                source: None,
            });
        }
    }

    fn collect_variable_declarator(&mut self, decl: &VariableDeclarator<'a>, exported: bool) {
        let var_name = match &decl.id {
            BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
            _ => None,
        };
        let role = detect_framework_role(self.source, self.file, &[], var_name, decl.init.as_ref());

        if let (Some(name), Some(init)) = (var_name, decl.init.as_ref()) {
            match init {
                Expression::ArrowFunctionExpression(arrow) => {
                    if let ArrowFunctionBody::FunctionBody(body) = &arrow.body {
                        self.facts.function_facts.push(build_function_fact(
                            self.line_index,
                            self.source,
                            self.file,
                            arrow.span,
                            name,
                            body,
                            role.clone(),
                        ));
                    }
                }
                Expression::FunctionExpression(func) => {
                    if let Some(body) = func.body.as_deref() {
                        self.facts.function_facts.push(build_function_fact(
                            self.line_index,
                            self.source,
                            self.file,
                            func.span,
                            name,
                            body,
                            role.clone(),
                        ));
                    }
                }
                _ => {}
            }
        }

        if let Some(name) = var_name
            && exported
        {
            let location = self.loc(decl.span);
            self.facts.export_facts.push(ExportFact {
                file: self.file.to_string(),
                name: name.to_string(),
                kind: "const".to_string(),
                framework_role: role,
                location,
                source: None,
            });
        }

        // Dynamic import destructuring: `const { a, b: c } = await import('./x')`
        if let BindingPattern::ObjectPattern(obj) = &decl.id
            && let Some(Expression::AwaitExpression(await_expr)) = decl.init.as_ref()
            && get_dynamic_import_source(&await_expr.argument).is_some()
        {
            for prop in &obj.properties {
                if !matches!(prop.value, BindingPattern::BindingIdentifier(_)) {
                    continue;
                }
                if let PropertyKey::StaticIdentifier(id) = &prop.key {
                    self.facts.dynamic_import_facts.push(DynamicImportFact {
                        accessed_name: id.name.to_string(),
                    });
                }
            }
        }
    }
}

impl<'a> Visit<'a> for FileCollector<'a, '_> {
    fn visit_export_from_declaration(&mut self, decl: &ExportFromDeclaration<'a>) {
        let Some(source_str) = decl.source.value.as_str() else {
            return;
        };
        for spec in &decl.specifiers {
            let location = self.loc(spec.span);
            let exported_name = spec.exported.name().as_str();
            self.facts.export_facts.push(ExportFact {
                file: self.file.to_string(),
                name: exported_name.to_string(),
                kind: "const".to_string(),
                framework_role: None,
                location,
                source: Some(source_str.to_string()),
            });
        }
    }

    fn visit_export_declaration(&mut self, decl: &ExportDeclaration<'a>) {
        let prev = self.export_ctx.replace(ExportCtx::Named(decl.span));
        self.visit_declaration(&decl.declaration);
        self.export_ctx = prev;
    }

    fn visit_export_default_declaration(&mut self, decl: &ExportDefaultDeclaration<'a>) {
        let prev = self.export_ctx.replace(ExportCtx::Default(decl.span));
        match &decl.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(func) => {
                self.collect_function_decl(func, self.export_ctx);
                let saved = self.export_ctx.take();
                walk::walk_function(self, func, oxc_syntax::scope::ScopeFlags::empty());
                self.export_ctx = saved;
            }
            ExportDefaultDeclarationKind::ClassDeclaration(class) => {
                self.collect_class_decl(class, self.export_ctx);
                let saved = self.export_ctx.take();
                walk::walk_class(self, class);
                self.export_ctx = saved;
            }
            other => {
                self.export_ctx = None;
                walk::walk_export_default_declaration_kind(self, other);
            }
        }
        self.export_ctx = prev;
    }

    fn visit_declaration(&mut self, decl: &Declaration<'a>) {
        match decl {
            Declaration::FunctionDeclaration(func) => {
                let ctx = self.export_ctx.take();
                self.collect_function_decl(func, ctx);
                walk::walk_function(self, func, oxc_syntax::scope::ScopeFlags::empty());
            }
            Declaration::ClassDeclaration(class) => {
                let ctx = self.export_ctx.take();
                self.collect_class_decl(class, ctx);
                walk::walk_class(self, class);
            }
            Declaration::VariableDeclaration(var_decl) => {
                let exported = self.export_ctx.take().is_some();
                for declarator in &var_decl.declarations {
                    self.collect_variable_declarator(declarator, exported);
                }
                walk::walk_variable_declaration(self, var_decl);
            }
            other => {
                self.export_ctx = None;
                walk::walk_declaration(self, other);
            }
        }
    }

    fn visit_function(&mut self, func: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        if func.r#type == FunctionType::FunctionDeclaration {
            let ctx = self.export_ctx.take();
            self.collect_function_decl(func, ctx);
        }
        walk::walk_function(self, func, flags);
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        if class.r#type == ClassType::ClassDeclaration {
            let ctx = self.export_ctx.take();
            self.collect_class_decl(class, ctx);
        }
        walk::walk_class(self, class);
    }

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        // Top-level exported ones were handled in visit_declaration; handle non-exported nested ones
        // Avoid double-visiting by checking via visit_variable_declaration instead.
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        for declarator in &decl.declarations {
            self.collect_variable_declarator(declarator, false);
        }
        walk::walk_variable_declaration(self, decl);
    }

    fn visit_import_declaration(&mut self, decl: &ImportDeclaration<'a>) {
        let mut imported_names = Vec::new();
        if let Some(specifiers) = &decl.specifiers {
            for spec in specifiers {
                match spec {
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                        imported_names.push(s.local.name.to_string());
                    }
                    ImportDeclarationSpecifier::ImportSpecifier(s) => {
                        imported_names.push(s.local.name.to_string());
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => {}
                }
            }
        }
        let _is_type_only = decl.import_kind == ImportOrExportKind::Type;
        if let Some(src) = decl.source.value.as_str() {
            self.facts.import_facts.push(ImportFact {
                file: self.file.to_string(),
                source: src.to_string(),
                imported_names,
            });
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Expression::StaticMemberExpression(member) = &call.callee
            && member.property.name == "then"
            && get_dynamic_import_source(&member.object).is_some()
            && let Some(arg) = call.arguments.first().and_then(|a| a.as_expression())
            && let Expression::ArrowFunctionExpression(arrow) = arg
            && let Some(param) = arrow.params.items.first()
            && let BindingPattern::BindingIdentifier(param_id) = &param.pattern
        {
            let param_name = param_id.name.as_str();
            let accessed = match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => body.statements.iter().find_map(|stmt| {
                    if let Statement::ReturnStatement(ret) = stmt {
                        ret.argument
                            .as_ref()
                            .and_then(|e| find_prop_access_on_param(e, param_name))
                    } else {
                        None
                    }
                }),
                ArrowFunctionBody::StaticMemberExpression(m) => {
                    if let Expression::Identifier(id) = &m.object
                        && id.name == param_name
                    {
                        Some(m.property.name.to_string())
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some(accessed_name) = accessed {
                self.facts
                    .dynamic_import_facts
                    .push(DynamicImportFact { accessed_name });
            }
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        let unwrapped = unwrap_parens(&member.object);
        if let Expression::AwaitExpression(await_expr) = unwrapped
            && get_dynamic_import_source(&await_expr.argument).is_some()
        {
            self.facts.dynamic_import_facts.push(DynamicImportFact {
                accessed_name: member.property.name.to_string(),
            });
        }
        walk::walk_static_member_expression(self, member);
    }
}

fn unwrap_parens<'a>(mut expr: &'a Expression<'a>) -> &'a Expression<'a> {
    while let Expression::ParenthesizedExpression(p) = expr {
        expr = &p.expression;
    }
    expr
}

fn get_dynamic_import_source<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
    if let Expression::ImportExpression(imp) = expr
        && let Expression::StringLiteral(lit) = &imp.source
    {
        return lit.value.as_str();
    }
    None
}

fn find_prop_access_on_param(expr: &Expression<'_>, param_name: &str) -> Option<String> {
    if let Expression::StaticMemberExpression(member) = expr
        && let Expression::Identifier(id) = &member.object
        && id.name == param_name
    {
        return Some(member.property.name.to_string());
    }
    None
}

fn collect_new_calls<'a>(
    body: &FunctionBody<'a>,
    source: &'a str,
    file: &'a str,
    line_index: &'a LineIndex,
    out: &mut Vec<CallFact>,
) {
    struct NewVisitor<'a, 'o> {
        source: &'a str,
        file: &'a str,
        line_index: &'a LineIndex,
        out: &'o mut Vec<CallFact>,
    }

    impl<'a> Visit<'a> for NewVisitor<'a, '_> {
        fn visit_new_expression(&mut self, expr: &oxc_ast::ast::NewExpression<'a>) {
            let span = expr.callee.span();
            let callee = &self.source[(span.start as usize).min(self.source.len())
                ..(span.end as usize).min(self.source.len())];
            self.out.push(CallFact {
                callee_expression: callee.to_string(),
                is_new_expression: true,
                location: self
                    .line_index
                    .span_to_location(self.source, expr.span, self.file),
            });
            walk::walk_new_expression(self, expr);
        }
    }

    let mut v = NewVisitor {
        source,
        file,
        line_index,
        out,
    };
    v.visit_function_body(body);
}

fn build_function_fact(
    line_index: &LineIndex,
    source: &str,
    file: &str,
    span: Span,
    name: &str,
    body: &FunctionBody<'_>,
    framework_role: Option<FrameworkRole>,
) -> FunctionFact {
    let location = line_index.span_to_location(source, span, file);
    FunctionFact {
        id: format!("{file}:{}:{}", location.start_line, location.start_column),
        name: name.to_string(),
        loc: location.end_line - location.start_line + 1,
        nesting_depth: compute_nesting_depth(body),
        cyclomatic_complexity: compute_cyclomatic_complexity(body),
        statement_count: body.statements.len(),
        normalized_body_signature: compute_normalized_body_signature(body),
        framework_role,
        location,
    }
}

fn compute_nesting_depth(body: &FunctionBody<'_>) -> usize {
    struct DepthVisitor {
        current: usize,
        max: usize,
    }

    impl DepthVisitor {
        fn enter(&mut self, f: impl FnOnce(&mut Self)) {
            self.current += 1;
            self.max = self.max.max(self.current);
            f(self);
            self.current -= 1;
        }
    }

    impl<'a> Visit<'a> for DepthVisitor {
        fn visit_if_statement(&mut self, it: &oxc_ast::ast::IfStatement<'a>) {
            self.enter(|s| walk::walk_if_statement(s, it));
        }
        fn visit_for_statement(&mut self, it: &oxc_ast::ast::ForStatement<'a>) {
            self.enter(|s| walk::walk_for_statement(s, it));
        }
        fn visit_for_in_statement(&mut self, it: &oxc_ast::ast::ForInStatement<'a>) {
            self.enter(|s| walk::walk_for_in_statement(s, it));
        }
        fn visit_for_of_statement(&mut self, it: &oxc_ast::ast::ForOfStatement<'a>) {
            self.enter(|s| walk::walk_for_of_statement(s, it));
        }
        fn visit_while_statement(&mut self, it: &oxc_ast::ast::WhileStatement<'a>) {
            self.enter(|s| walk::walk_while_statement(s, it));
        }
        fn visit_do_while_statement(&mut self, it: &oxc_ast::ast::DoWhileStatement<'a>) {
            self.enter(|s| walk::walk_do_while_statement(s, it));
        }
        fn visit_switch_statement(&mut self, it: &oxc_ast::ast::SwitchStatement<'a>) {
            self.enter(|s| walk::walk_switch_statement(s, it));
        }
        fn visit_catch_clause(&mut self, it: &oxc_ast::ast::CatchClause<'a>) {
            self.enter(|s| walk::walk_catch_clause(s, it));
        }
    }

    let mut v = DepthVisitor { current: 0, max: 0 };
    v.visit_function_body(body);
    v.max
}

fn compute_cyclomatic_complexity(body: &FunctionBody<'_>) -> usize {
    struct ComplexityVisitor {
        complexity: usize,
    }

    impl<'a> Visit<'a> for ComplexityVisitor {
        fn visit_if_statement(&mut self, it: &oxc_ast::ast::IfStatement<'a>) {
            self.complexity += 1;
            walk::walk_if_statement(self, it);
        }
        fn visit_for_statement(&mut self, it: &oxc_ast::ast::ForStatement<'a>) {
            self.complexity += 1;
            walk::walk_for_statement(self, it);
        }
        fn visit_for_in_statement(&mut self, it: &oxc_ast::ast::ForInStatement<'a>) {
            self.complexity += 1;
            walk::walk_for_in_statement(self, it);
        }
        fn visit_for_of_statement(&mut self, it: &oxc_ast::ast::ForOfStatement<'a>) {
            self.complexity += 1;
            walk::walk_for_of_statement(self, it);
        }
        fn visit_while_statement(&mut self, it: &oxc_ast::ast::WhileStatement<'a>) {
            self.complexity += 1;
            walk::walk_while_statement(self, it);
        }
        fn visit_do_while_statement(&mut self, it: &oxc_ast::ast::DoWhileStatement<'a>) {
            self.complexity += 1;
            walk::walk_do_while_statement(self, it);
        }
        fn visit_switch_case(&mut self, it: &oxc_ast::ast::SwitchCase<'a>) {
            if it.test.is_some() {
                self.complexity += 1;
            }
            walk::walk_switch_case(self, it);
        }
        fn visit_catch_clause(&mut self, it: &oxc_ast::ast::CatchClause<'a>) {
            self.complexity += 1;
            walk::walk_catch_clause(self, it);
        }
        fn visit_conditional_expression(&mut self, it: &oxc_ast::ast::ConditionalExpression<'a>) {
            self.complexity += 1;
            walk::walk_conditional_expression(self, it);
        }
        fn visit_logical_expression(&mut self, it: &LogicalExpression<'a>) {
            if matches!(it.operator, LogicalOperator::And | LogicalOperator::Or) {
                self.complexity += 1;
            }
            walk::walk_logical_expression(self, it);
        }
    }

    let mut v = ComplexityVisitor { complexity: 1 };
    v.visit_function_body(body);
    v.complexity
}

fn compute_normalized_body_signature(body: &FunctionBody<'_>) -> String {
    struct SigVisitor {
        parts: Vec<String>,
    }

    impl<'a> Visit<'a> for SigVisitor {
        fn visit_identifier_reference(&mut self, _: &oxc_ast::ast::IdentifierReference<'a>) {
            self.parts.push("ID".into());
        }
        fn visit_binding_identifier(&mut self, _: &oxc_ast::ast::BindingIdentifier<'a>) {
            self.parts.push("ID".into());
        }
        fn visit_identifier_name(&mut self, _: &oxc_ast::ast::IdentifierName<'a>) {
            self.parts.push("ID".into());
        }
        fn visit_label_identifier(&mut self, _: &oxc_ast::ast::LabelIdentifier<'a>) {
            self.parts.push("ID".into());
        }
        fn visit_string_literal(&mut self, _: &oxc_ast::ast::StringLiteral<'a>) {
            self.parts.push("LIT".into());
        }
        fn visit_numeric_literal(&mut self, _: &oxc_ast::ast::NumericLiteral<'a>) {
            self.parts.push("LIT".into());
        }
        fn visit_boolean_literal(&mut self, _: &oxc_ast::ast::BooleanLiteral) {
            self.parts.push("LIT".into());
        }
        fn visit_null_literal(&mut self, _: &oxc_ast::ast::NullLiteral) {
            self.parts.push("NULL".into());
        }
        fn visit_statement(&mut self, it: &Statement<'a>) {
            self.parts
                .push(format!("S:{:?}", std::mem::discriminant(it)));
            walk::walk_statement(self, it);
        }
        fn visit_expression(&mut self, it: &Expression<'a>) {
            match it {
                Expression::Identifier(_)
                | Expression::StringLiteral(_)
                | Expression::NumericLiteral(_)
                | Expression::BooleanLiteral(_)
                | Expression::NullLiteral(_) => {}
                _ => self
                    .parts
                    .push(format!("E:{:?}", std::mem::discriminant(it))),
            }
            walk::walk_expression(self, it);
        }
        fn visit_variable_declaration(&mut self, it: &VariableDeclaration<'a>) {
            self.parts.push(format!("VAR:{:?}", it.kind));
            walk::walk_variable_declaration(self, it);
        }
        fn visit_binary_expression(&mut self, it: &BinaryExpression<'a>) {
            self.parts.push(format!("BIN:{:?}", it.operator));
            walk::walk_binary_expression(self, it);
        }
        fn visit_logical_expression(&mut self, it: &LogicalExpression<'a>) {
            self.parts.push(format!("LOG:{:?}", it.operator));
            walk::walk_logical_expression(self, it);
        }
        fn visit_unary_expression(&mut self, it: &UnaryExpression<'a>) {
            self.parts.push(format!("UN:{:?}", it.operator));
            walk::walk_unary_expression(self, it);
        }
        fn visit_update_expression(&mut self, it: &UpdateExpression<'a>) {
            self.parts
                .push(format!("UPD:{:?}:{}", it.operator, it.prefix));
            walk::walk_update_expression(self, it);
        }
        fn visit_assignment_expression(&mut self, it: &AssignmentExpression<'a>) {
            self.parts.push(format!("ASN:{:?}", it.operator));
            walk::walk_assignment_expression(self, it);
        }
    }

    let mut v = SigVisitor { parts: Vec::new() };
    v.visit_function_body(body);
    v.parts.join("|")
}

fn decorator_name<'a>(dec: &'a Decorator<'a>) -> Option<&'a str> {
    match &dec.expression {
        Expression::Identifier(id) => Some(id.name.as_str()),
        Expression::CallExpression(call) => match &call.callee {
            Expression::Identifier(id) => Some(id.name.as_str()),
            _ => None,
        },
        _ => None,
    }
}

fn is_hono_router_init(source: &str, expr: &Expression<'_>) -> bool {
    let mut curr = expr;
    loop {
        if let Expression::ParenthesizedExpression(p) = curr {
            curr = &p.expression;
            continue;
        }
        if let Expression::NewExpression(ne) = curr {
            let callee = match &ne.callee {
                Expression::Identifier(id) => id.name.as_str(),
                other => {
                    let s = other.span();
                    &source
                        [(s.start as usize).min(source.len())..(s.end as usize).min(source.len())]
                }
            };
            return matches!(callee, "Hono" | "OpenAPIHono");
        }
        if let Expression::CallExpression(call) = curr {
            match &call.callee {
                Expression::StaticMemberExpression(member) => {
                    let method = member.property.name.as_str();
                    if matches!(
                        method,
                        "get"
                            | "post"
                            | "put"
                            | "delete"
                            | "patch"
                            | "all"
                            | "on"
                            | "use"
                            | "route"
                            | "basePath"
                            | "openapi"
                            | "doc"
                            | "swaggerUI"
                    ) {
                        curr = &member.object;
                        continue;
                    }
                    if matches!(method, "createApp" | "createHandlers") {
                        return true;
                    }
                }
                Expression::Identifier(id) => {
                    if matches!(
                        id.name.as_str(),
                        "createApp" | "createHandlers" | "createRoute"
                    ) {
                        return true;
                    }
                }
                _ => {}
            }
            curr = &call.callee;
            continue;
        }
        break;
    }
    false
}

fn is_hono_middleware_init(expr: &Expression<'_>) -> bool {
    let curr = unwrap_parens(expr);
    if let Expression::CallExpression(call) = curr {
        match &call.callee {
            Expression::Identifier(id) if id.name == "createMiddleware" => return true,
            Expression::StaticMemberExpression(m) if m.property.name == "createMiddleware" => {
                return true;
            }
            _ => {}
        }
    }
    false
}

fn role(framework: Framework, role_name: &str, confidence: &str) -> FrameworkRole {
    FrameworkRole {
        framework,
        role: role_name.to_string(),
        confidence: confidence.to_string(),
    }
}

fn matches_next_ext(ext: &str) -> bool {
    matches!(ext, "tsx" | "ts" | "jsx" | "js")
}

fn detect_framework_role(
    source: &str,
    file: &str,
    decorators: &[Decorator<'_>],
    var_name: Option<&str>,
    var_init: Option<&Expression<'_>>,
) -> Option<FrameworkRole> {
    let norm_file = file.replace('\\', "/");
    let file_name = norm_file
        .rsplit('/')
        .next()
        .unwrap_or(&norm_file)
        .to_ascii_lowercase();

    let is_nest_import = source.contains("@nestjs/");
    let is_angular_import = source.contains("@angular/");
    let is_hono_import = source.contains("'hono'")
        || source.contains("\"hono\"")
        || source.contains("from \"hono")
        || source.contains("from 'hono")
        || source.contains("@hono/");

    if let Some(init) = var_init {
        if is_hono_middleware_init(init) {
            return Some(role(Framework::Hono, "middleware", "high"));
        }
        if is_hono_router_init(source, init) {
            return Some(role(Framework::Hono, "route-handler", "high"));
        }
        if is_hono_import
            && let Some(name) = var_name
            && name.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
            && (norm_file.ends_with(".tsx") || source.contains("hono/jsx"))
        {
            return Some(role(Framework::Hono, "component", "high"));
        }
    }

    for dec in decorators {
        let Some(name) = decorator_name(dec) else {
            continue;
        };
        let matched = match name {
            "Component" => Some(role(Framework::Angular, "component", "high")),
            "Directive" => Some(role(Framework::Angular, "directive", "high")),
            "Pipe" => Some(role(Framework::Angular, "pipe", "high")),
            "NgModule" => Some(role(Framework::Angular, "module", "high")),
            "Controller" => Some(role(Framework::Nestjs, "controller", "high")),
            "Module" => Some(role(Framework::Nestjs, "module", "high")),
            "Resolver" => Some(role(Framework::Nestjs, "resolver", "high")),
            "WebSocketGateway" | "Gateway" => Some(role(Framework::Nestjs, "gateway", "high")),
            "Catch" => Some(role(Framework::Nestjs, "filter", "high")),
            "Injectable" => {
                let fw = if is_nest_import {
                    Framework::Nestjs
                } else if is_angular_import {
                    Framework::Angular
                } else {
                    Framework::Nestjs
                };
                Some(role(fw, "service", "high"))
            }
            "Get" | "Post" | "Put" | "Delete" | "Patch" | "Options" | "Head" | "All" => {
                Some(role(Framework::Nestjs, "route-handler", "high"))
            }
            "SubscribeMessage" => Some(role(Framework::Nestjs, "gateway", "high")),
            "Query" | "Mutation" | "Subscription" => {
                Some(role(Framework::Nestjs, "resolver", "high"))
            }
            _ => None,
        };
        if matched.is_some() {
            return matched;
        }
    }

    if is_hono_import {
        if matches!(
            file_name.as_str(),
            "index.ts" | "server.ts" | "app.ts" | "worker.ts" | "main.ts"
        ) || source.contains("export default app")
            || source.contains("export default {")
            || source.contains("serve(")
            || source.contains("Deno.serve(")
            || source.contains("handle(")
        {
            return Some(role(Framework::Hono, "entry-point", "high"));
        }
        if norm_file.ends_with(".routes.ts")
            || norm_file.ends_with(".route.ts")
            || norm_file.contains("/routes/")
            || norm_file.contains("/handlers/")
        {
            return Some(role(Framework::Hono, "route-handler", "high"));
        }
        if norm_file.ends_with(".middleware.ts") || norm_file.contains("/middleware/") {
            return Some(role(Framework::Hono, "middleware", "high"));
        }
    }

    if matches!(
        file_name.as_str(),
        "main.ts" | "main.server.ts" | "app.config.ts" | "app.routes.ts"
    ) || source.contains("bootstrapApplication(")
        || source.contains("NestFactory.create(")
    {
        if is_nest_import || source.contains("NestFactory.create(") {
            return Some(role(Framework::Nestjs, "entry-point", "high"));
        }
        if is_angular_import || source.contains("bootstrapApplication(") {
            return Some(role(Framework::Angular, "entry-point", "high"));
        }
    }

    if norm_file.ends_with(".component.ts") || norm_file.ends_with(".component.tsx") {
        return Some(role(Framework::Angular, "component", "medium"));
    }
    if norm_file.ends_with(".directive.ts") {
        return Some(role(Framework::Angular, "directive", "medium"));
    }
    if norm_file.ends_with(".pipe.ts") {
        return Some(role(Framework::Angular, "pipe", "medium"));
    }
    if norm_file.ends_with(".module.ts") {
        let fw = if is_nest_import {
            Framework::Nestjs
        } else {
            Framework::Angular
        };
        return Some(role(fw, "module", "medium"));
    }
    if norm_file.ends_with(".controller.ts") {
        return Some(role(Framework::Nestjs, "controller", "medium"));
    }
    if norm_file.ends_with(".resolver.ts") {
        return Some(role(Framework::Nestjs, "resolver", "medium"));
    }
    if norm_file.ends_with(".gateway.ts") {
        return Some(role(Framework::Nestjs, "gateway", "medium"));
    }
    if norm_file.ends_with(".guard.ts") {
        let fw = if is_nest_import {
            Framework::Nestjs
        } else {
            Framework::Angular
        };
        return Some(role(fw, "guard", "medium"));
    }
    if norm_file.ends_with(".interceptor.ts") {
        let fw = if is_nest_import {
            Framework::Nestjs
        } else {
            Framework::Angular
        };
        return Some(role(fw, "interceptor", "medium"));
    }
    if norm_file.ends_with(".filter.ts") {
        return Some(role(Framework::Nestjs, "filter", "medium"));
    }
    if norm_file.ends_with(".service.ts") {
        if is_nest_import {
            return Some(role(Framework::Nestjs, "service", "medium"));
        }
        if is_angular_import {
            return Some(role(Framework::Angular, "service", "medium"));
        }
        if is_hono_import {
            return Some(role(Framework::Hono, "service", "medium"));
        }
        return None;
    }

    let is_next_app_dir = norm_file.contains("/app/") || norm_file.starts_with("app/");
    if is_next_app_dir && let Some((stem, ext)) = file_name.rsplit_once('.') {
        if matches_next_ext(ext)
            && matches!(
                stem,
                "page"
                    | "layout"
                    | "template"
                    | "loading"
                    | "error"
                    | "global-error"
                    | "not-found"
                    | "default"
            )
        {
            return Some(role(Framework::Nextjs, "component", "high"));
        }
        if matches_next_ext(ext) && stem == "route" {
            return Some(role(Framework::Nextjs, "route-handler", "high"));
        }
    }

    if norm_file.contains("/pages/api/") || norm_file.starts_with("pages/api/") {
        return Some(role(Framework::Nextjs, "route-handler", "high"));
    }
    if norm_file.contains("/pages/") || norm_file.starts_with("pages/") {
        return Some(role(Framework::Nextjs, "component", "high"));
    }

    if let Some((stem, ext)) = file_name.rsplit_once('.') {
        if stem == "middleware" && matches_next_ext(ext) {
            return Some(role(Framework::Nextjs, "middleware", "high"));
        }
        if stem == "instrumentation" && matches!(ext, "ts" | "js") {
            return Some(role(Framework::Nextjs, "entry-point", "high"));
        }
    }

    None
}
