# Research: Porting `typescript-adapter.ts` from TypeScript 7 `unstable/ast` to `oxc_parser`

This document maps every AST query, metric, and semantic detail in [`src/core/adapter/typescript-adapter.ts`](../../src/core/adapter/typescript-adapter.ts) to the Rust **Oxc** parser ecosystem, highlighting traps where TypeScript's compiler AST and Oxc's ESTree-aligned AST diverge.

---

## 1. Crate Versions & Core APIs

Latest stable versions on crates.io (all Oxc crates are version-locked in lockstep):

| Crate | Version | Role | Docs |
|---|---|---|---|
| `oxc_allocator` | `0.159.0` | Arena allocator (`Allocator`) owning AST nodes | https://docs.rs/oxc_allocator/latest/oxc_allocator/ |
| `oxc_span` | `0.159.0` | `Span { start: u32, end: u32 }`, `GetSpan`, `SourceType` | https://docs.rs/oxc_span/latest/oxc_span/ |
| `oxc_ast` | `0.159.0` | ESTree/TS AST types (`Program`, `Function`, `Class`, `Statement`, `Expression`, etc.) | https://docs.rs/oxc_ast/latest/oxc_ast/ |
| `oxc_ast_visit` | `0.159.0` | `Visit<'a>` trait + `walk::walk_*` helpers | https://docs.rs/oxc_ast_visit/latest/oxc_ast_visit/ |
| `oxc_parser` | `0.159.0` | `Parser`, `ParseOptions`, `ParserReturn` | https://docs.rs/oxc_parser/latest/oxc_parser/ |

### Minimal Parse Pipeline

```rust
use std::path::Path;
use oxc_allocator::Allocator;
use oxc_parser::{ParseOptions, Parser};
use oxc_span::SourceType;

let allocator = Allocator::default();
let source_type = SourceType::from_path(Path::new(&file))
    .unwrap_or_else(|_| SourceType::ts());
let ret = Parser::new(&allocator, &source_text, source_type)
    .with_options(ParseOptions {
        preserve_parens: true, // see Section 4.7
        ..ParseOptions::default()
    })
    .parse();
// ret.program: Program<'a>
// ret.errors: Vec<OxcDiagnostic>
// ret.panicked: bool
```

---

## 2. Complete Inventory of `typescript-adapter.ts` AST Queries & Metrics

### 2.1 Top-Level Dispatch (`collectNodeFacts`, `typescript-adapter.ts:117-145`)

The TS adapter runs a single recursive pre-order traversal (`sourceFile.forEachChild(visit)`) and dispatches on 7 node kinds, **always recursing into children afterwards** (lines 110–114):

| TS Node (`typescript-adapter.ts`) | Condition | Collected Facts | Oxc Equivalent (`oxc_ast::ast`) |
|---|---|---|---|
| `FunctionDeclaration` (`:118`) | `node.body` present (skips overload signatures & `declare function`) | `FunctionFact`; `ExportFact` (`kind: 'function'` or `'default'`) if exported | `Function` with `r#type == FunctionType::FunctionDeclaration` and `body.is_some()` |
| `ClassDeclaration` (`:122`) | always (not `ClassExpression`) | `ClassFact`, `FunctionFact` per method, `CallFact` for `new` inside methods; `ExportFact` (`kind: 'class'` or `'default'`) if exported | `Class` with `r#type == ClassType::ClassDeclaration` |
| `ImportDeclaration` (`:126`) | `moduleSpecifier` is `StringLiteral` | `ImportFact` | `ImportDeclaration` (`source: StringLiteral`) |
| `ExportDeclaration` (`:130`) | has `moduleSpecifier` (`StringLiteral`) AND `NamedExports` (`export { a, b } from './x'`) | `ExportFact` (`kind: 'const'`, `source`) per specifier | `ExportNamedDeclaration` with `source.is_some()` and `!specifiers.is_empty()` |
| `VariableDeclaration` (`:134`) | (a) `Identifier` + block-bodied `ArrowFunction`/`FunctionExpression` init; (b) `Identifier` + parent `VariableStatement` has `export`; (c) `ObjectBindingPattern` + `await import('...')` | `FunctionFact`, `ExportFact` (`kind: 'const'`), `DynamicImportFact` | `VariableDeclarator` (export status comes from enclosing `ExportNamedDeclaration`) |
| `CallExpression` (`:138`) | `import('...').then(m => m.foo)` or `.then(m => { return m.foo; })` | `DynamicImportFact` | `CallExpression` whose `callee` is `MemberExpression::StaticMemberExpression` (`.then`) on `Expression::ImportExpression` |
| `PropertyAccessExpression` (`:142`) | `(await import('...')).foo` or `await import('...').foo` | `DynamicImportFact` | `StaticMemberExpression` whose `object` (unwrapping `ParenthesizedExpression`) is `AwaitExpression(ImportExpression)` |

### 2.2 Detailed Fact Extraction Rules

1. **Function metrics (`toFunctionFact`, `typescript-adapter.ts:708-731`)**:
   - `id`: `${file}:${location.startLine}:${location.startColumn}`
   - `name`: `nameOverride` (variable name for `const f = () => {}`), else `node.name.getText(sourceFile)` for `FunctionDeclaration`/`MethodDeclaration`, else `'<anonymous>'` (`:733-738`).
   - `loc`: `location.endLine - location.startLine + 1` (`:723`).
   - `statementCount`: `body.statements.length` (`:726`) — top-level statements in the function's `Block` only (not recursive).
   - `nestingDepth` (`:784-806`): max nesting depth inside `body` (starts at `0` for `body`'s direct children). Increments by 1 for each of 8 kinds:
     `IfStatement`, `ForStatement`, `ForInStatement`, `ForOfStatement`, `WhileStatement`, `DoStatement`, `SwitchStatement`, `CatchClause`.
     *(Note: `else if` in TS is an `IfStatement` child of the outer `IfStatement`, so `if () {} else if () {}` has depth 2! Oxc also represents `else if` as `IfStatement { alternate: Some(Statement::IfStatement(...)) }`, matching TS identically.)*
   - `cyclomaticComplexity` (`:808-838`): starts at `1`, adds `+1` for each of 9 node kinds:
     `IfStatement`, `ForStatement`, `ForInStatement`, `ForOfStatement`, `WhileStatement`, `DoStatement`, `CaseClause` (NOT `DefaultClause`! In oxc, `SwitchCase` with `test.is_some()`), `CatchClause`, `ConditionalExpression`,
     PLUS `+1` for `BinaryExpression` with `&&` (`AmpersandAmpersandToken`) or `||` (`BarBarToken`).
     *(Note: `??` nullish coalescing is **NOT** counted in TS `:828-829`! In oxc, `&&` and `||` live on `LogicalExpression` with `LogicalOperator::And | LogicalOperator::Or`, while `LogicalOperator::Coalesce` must be excluded.)*
   - `normalizedBodySignature` (`:840-863`): see Section 4.3.

2. **Class methods & `new` expressions (`collectClassMethods`, `:242-258`; `collectNewExpressionCalls`, `:680-700`)**:
   - Only `MethodDeclaration` with a `body` is collected (`:250`). Constructors, getters, setters, abstract methods, and arrow-function class properties are **not** collected as class methods here (though arrow properties aren't `VariableDeclaration`s either).
   - `CallFact`s are **only** collected for `NewExpression` nodes inside class method bodies (`:255`), recording `calleeExpression` (`current.expression.getText(sourceFile)`), `isNewExpression: true`, and `argumentCount` (`current.arguments?.length ?? 0`).
   - `implementsInterfaces` (`:761-770`): for each `HeritageClause` with `SyntaxKind.ImplementsKeyword`, pushes `type.expression.getText(sourceFile)` (i.e., the base identifier/member expression **without** generic type arguments).

3. **Imports (`toImportFact`, `:655-678`)**:
   - `importedNames`: default binding name (`import Foo from ...`) + each named import's **local** binding name (`element.name.text`, so `import { a as b }` records `"b"`). Namespace imports (`import * as ns`) are **not** added to `importedNames`.
   - `isTypeOnly`: `importClause?.phaseModifier === SyntaxKind.TypeKeyword` (top-level `import type ...`; individual inline `import { type Foo }` has `isTypeOnly: false`).

4. **Framework role detection (`detectFrameworkRole`, `:455-634`)**:
   - Uses raw substring checks on `sourceFile.text` (`@nestjs/`, `@angular/`, `'hono'`, `"hono"`, `from "hono`, `from 'hono`, `@hono/`, `hono/jsx`, `export default app`, `export default {`, `serve(`, `Deno.serve(`, `handle(`, `bootstrapApplication(`, `NestFactory.create(`).
   - Inspects decorators on `FunctionDeclaration`, `ClassDeclaration`, `MethodDeclaration`, and `VariableDeclaration` (`:362-385`), matching `@Name` or `@Name(...)` where `Name` is an `Identifier`.
   - Inspects Hono router/middleware initializer chains (`:387-453`), unwrapping `ParenthesizedExpression`, `NewExpression` (`Hono`, `OpenAPIHono`), and chained `CallExpression`s.
   - Falls back to normalized file path (`\` -> `/`) and lowercased basename checks (`:570-631`).

---

## 3. Line/Column & File LOC Calculation

### 3.1 `toLocation` (`typescript-adapter.ts:772-782`)

```ts
const start = sourceFile.getLineAndCharacterOfPosition(node.getStart(sourceFile));
const end = sourceFile.getLineAndCharacterOfPosition(node.getEnd());
return {
  file,
  startLine: start.line + 1,
  startColumn: start.character + 1,
  endLine: end.line + 1,
  endColumn: end.character + 1,
};
```

- **1-based lines and 1-based UTF-16 columns.**
- `node.getStart(sourceFile)` skips leading trivia (whitespace and comments); `node.getEnd()` is the exclusive end offset.
- **Good news for Oxc**: `oxc_span::Span` (`start..end`) already excludes leading trivia and uses an exclusive `end`, matching `node.getStart(sourceFile)..node.getEnd()`!
- **Trap — UTF-8 vs UTF-16**: `oxc_span::Span` stores **UTF-8 byte offsets** (`u32`), whereas TypeScript computes `character` in **UTF-16 code units**. For ASCII lines they are identical; for lines containing non-ASCII characters (emoji, CJK, accented characters), a 4-byte UTF-8 emoji is 2 UTF-16 code units (surrogate pair) and a 3-byte UTF-8 char is 1 UTF-16 code unit.
  - **Fix**: Build a lightweight `LineIndex` per file scanning `source_text.as_bytes()` for line breaks (`\r\n`, `\n`, `\r`, plus Unicode `\u{2028}`/`\u{2029}` if full JS parity is desired). To convert a byte offset `offset` to `(line_1based, col_1based_utf16)`:
    1. Binary-search `line_starts` for the largest `line_start <= offset`.
    2. `line = idx + 1`.
    3. `col = source_text[line_start..offset].encode_utf16().count() + 1` (fast-path: if `source_text[line_start..offset].is_ascii()`, `col = (offset - line_start) + 1`).

### 3.2 File LOC (`typescript-adapter.ts:98-100`)

```ts
const loc = sourceFile.getLineAndCharacterOfPosition(sourceFile.end).line;
facts.fileLocMap.set(file, loc);
facts.totalLoc += loc;
```

- **CRITICAL TRAP**: Notice there is **no `+ 1`** on line 98!
  - `getLineAndCharacterOfPosition(sourceFile.end).line` returns the **0-based** line index of EOF.
  - That equals the exact **number of line terminators** in the file (`line_starts.len() - 1`):
    - Empty file `""` -> `0`
    - `"const x = 1;"` (no trailing newline) -> `0`
    - `"const x = 1;\n"` (with trailing LF or CRLF) -> `1`
    - 10 lines ending with `\r\n` -> `10`
  - **CRLF vs LF**: `\r\n` is treated as a **single** line terminator by TypeScript (not two). Do **not** use `source.lines().count()` in Rust, because `"const x = 1;".lines().count()` returns `1` whereas TS returns `0`! Using `line_starts.len() - 1` (where `\r\n` advances once) matches TS 100% identically.

---

## 4. Semantic Traps: TypeScript 7 `unstable/ast` vs `oxc_parser`

### 4.1 `export` Modifiers vs Wrapper Nodes
- **TypeScript**: `export` and `default` are `modifiers` on `FunctionDeclaration`, `ClassDeclaration`, and `VariableStatement` (`hasExportModifier`, `hasDefaultModifier`, `isVariableDeclarationExported`, `:317-360`).
  - Furthermore, `node.getStart(sourceFile)` on `export function foo() {}` starts at the `export` keyword (column 1), so `FunctionFact.location` and `ExportFact.location` share the `export` start position!
- **Oxc / ESTree**: `export` is a **wrapper statement** (`Statement::ExportNamedDeclaration` or `Statement::ExportDefaultDeclaration`) wrapping `declaration: Option<Declaration>` or `ExportDefaultDeclarationKind`.
  - **Trap 1**: Track an `export_context: Option<(ExportKind, Span)>` flag while visiting `ExportNamedDeclaration` / `ExportDefaultDeclaration` so inner `Function`, `Class`, and `VariableDeclarator` know they are exported.
  - **Trap 2 (Span/ID parity!)**: In Oxc, `Function.span` inside `export function foo() {}` starts at `function`, **not** at `export`! Meanwhile in TS, `FunctionDeclaration.getStart()` starts at `export` (so `startColumn = 1`, not `8`), and `VariableDeclaration.getStart()` starts at the identifier (not `export const`). Check whether downstream tests or `Fact.id` expect the `export` span start for exported functions/classes — if exact column parity with TS is required, use the enclosing `ExportNamedDeclaration.span.start` (or `ExportDefaultDeclaration.span.start`) for exported `FunctionDeclaration`/`ClassDeclaration` (while keeping `VariableDeclarator.span` for `export const x = ...`).
  - **Trap 3**: `export default class {}` or `export default function () {}` in Oxc uses `ExportDefaultDeclarationKind::ClassDeclaration` / `FunctionDeclaration` (with `id: None` -> name `'<anonymous>'`, `kind: 'default'`).

### 4.2 Decorators Placement & Scope
- **TypeScript**: Decorators are in `node.modifiers` with `kind === SyntaxKind.Decorator` (`:362-373`). For `@Controller() export class AppController {}`, TS attaches `@Controller()` to `ClassDeclaration.modifiers` and `node.getStart()` starts at `@Controller()`.
- **Oxc**: Decorators live in `class.decorators: Vec<Decorator>` and `method.decorators: Vec<Decorator>`.
  - **Trap**: Under TC39 decorators (`export @Dec class Foo {}` vs `@Dec export class Foo {}`), Oxc parses decorators before `export` onto `Class.decorators` as well, and `Class.span.start` may or may not include decorators depending on placement. Verify `class.decorators` is checked for both `export @Dec class` and `@Dec export class`.
  - **Decorator expression**: `dec.expression` is `Expression::Identifier(id)` -> `id.name`, or `Expression::CallExpression(call)` where `call.callee` is `Expression::Identifier(id)` -> `id.name` (`:375-385`).

### 4.3 `normalizedBodySignature` (`typescript-adapter.ts:840-863`)
- **How TS computes it**: Pre-order walk of `body` (`Block`) pushing:
  - `'ID'` for `Identifier` (no recursion)
  - `'LIT'` for `StringLiteral`, `NumericLiteral`, `TrueKeyword`, `FalseKeyword` (no recursion)
  - `SyntaxKind[current.kind]` for everything else, then recursing via `forEachChild`
  - Joined with `'|'`.
- **Where it is used**: Only as a `Map<string, FunctionFact[]>` grouping key in [`src/core/rules/dry-exact-duplicate.ts:10-12`](../../src/core/rules/dry-exact-duplicate.ts#L9-L13) (not emitted in JSON `Finding`/`AnalysisResult`).
- **CRITICAL Oxc Traps**:
  1. **Operators are enum fields, not child nodes!** In TS, `BinaryExpression` visits `operatorToken` (`PlusToken`, `MinusToken`, etc.) via `forEachChild`. In Oxc, `BinaryExpression.operator`, `LogicalExpression.operator`, `UnaryExpression.operator`, `UpdateExpression.operator`, `AssignmentExpression.operator`, and `VariableDeclaration.kind` (`var`/`let`/`const`) are **enum fields**, NOT visited by `Visit`. If you only push node tags in `Visit`, `a + b` and `a - b` will produce identical signatures and cause false-positive DRY findings! **Fix**: Explicitly push the operator/kind discriminant (e.g., `format!("BIN:{:?}", expr.operator)`).
  2. **4 Identifier types in Oxc**: `IdentifierReference`, `BindingIdentifier`, `IdentifierName`, and `LabelIdentifier` must all emit `'ID'` (except `null`, which is `NullLiteral` and must **not** emit `'LIT'`, matching TS where `NullKeyword` is not collapsed).
  3. **Literals**: `StringLiteral`, `NumericLiteral`, and `BooleanLiteral` -> `'LIT'`. Keep `NullLiteral`, `BigIntLiteral`, `RegExpLiteral`, and `TemplateLiteral` distinct (matching TS `:848-856`).
  4. **Syntax-kind parity**: Because `dry-exact-duplicate.ts` only compares signatures for equality across functions in the same run, using canonical Oxc tags + operator discriminants produces identical duplicate groups without needing to emulate every TS `SyntaxKind` name (unless unit tests assert directly on `FunctionFact.normalizedBodySignature` strings).

### 4.4 `MethodDefinition` vs `MethodDeclaration`
- **TypeScript**: `isMethodDeclaration(member)` (`:250`) matches **only** regular methods — it returns `false` for `constructor`, `get foo()`, and `set foo(v)`.
- **Oxc**: `ClassElement::MethodDefinition(m)` covers all four via `m.kind: MethodDefinitionKind` (`Constructor`, `Method`, `Get`, `Set`).
- **Fix**: Filter strictly on `m.kind == MethodDefinitionKind::Method && m.value.body.is_some()` (and exclude `m.r#type == MethodDefinitionType::TSAbstractMethodDefinition` / bodyless overloads, which have `body.is_none()`).

### 4.5 Dynamic `import()` Representation
- **TypeScript**: `import('./x')` is a `CallExpression` where `isImportExpression(node.expression)` is true (`:348-352`).
- **Oxc**: `import('./x')` is a dedicated `Expression::ImportExpression(imp)` where `imp.source` is the argument `Expression` (check `Expression::StringLiteral(s)` -> `s.value.as_str()`). It is **not** a `CallExpression`.
- This affects all 3 dynamic import patterns in `typescript-adapter.ts`:
  1. `(await import('./x')).foo` (`:147-166`) -> `StaticMemberExpression` -> unwrap `ParenthesizedExpression` -> `AwaitExpression` -> `ImportExpression`.
  2. `import('./x').then(m => m.foo)` / `.then(m => { return m.foo; })` (`:168-197`) -> `CallExpression` -> `StaticMemberExpression` (property `.then`) -> `ImportExpression`. Note: in Oxc, an expression-bodied arrow function `m => m.foo` has `arrow.expression == true` and `arrow.body.statements` contains a single `Statement::ExpressionStatement(expr)`!
  3. `const { foo, bar: baz } = await import('./x')` (`:324-346`) -> `VariableDeclarator` with `BindingPatternKind::ObjectPattern` and `init: Some(Expression::AwaitExpression(ImportExpression))`. Note: for `{ bar: baz }`, TS `:337` uses `propertyName` (`"bar"`) if present and `Identifier`, else `name` (`"foo"`). In Oxc, `BindingProperty.key` is `PropertyKey::StaticIdentifier(id)` -> `id.name` (even for shorthand `{ foo }`, `key` is `foo`!). Verify `prop.value` is `BindingIdentifier` (matching TS `isIdentifier(element.name)`).

### 4.6 Arrow Functions & Block-Bodied Check
- **TypeScript**: `isBlockBodiedFunctionExpression` (`:704-706`) checks `(isArrowFunction || isFunctionExpression) && isBlock(node.body)`.
- **Oxc TRAP**: In `oxc_ast`, `ArrowFunctionExpression.body` is **always** `FunctionBody<'a>` (even for concise expression bodies like `const f = () => 42`!).
- **Fix**: Check `!arrow.expression` to distinguish block-bodied arrows (`() => { return 42; }`) from expression-bodied arrows (`() => 42`). Forgetting `!arrow.expression` would falsely collect every concise arrow function!

### 4.7 `ParenthesizedExpression` & `ParseOptions::preserve_parens`
- **Oxc**: `ParseOptions::preserve_parens` defaults to `true`, producing `Expression::ParenthesizedExpression` nodes (matching TS).
- Keep `preserve_parens: true` if you want exact structural parity with TS (and unwrap `Expression::ParenthesizedExpression` in `collectAwaitedImportPropertyAccess`, `isHonoRouterInit`, `isHonoMiddlewareInit`, just like TS `:153, :390, :441`). Or set `preserve_parens: false` to skip manual unwrapping, noting that `(a + b)` and `a + b` will then produce identical `normalizedBodySignature`s (arguably even cleaner for DRY).

### 4.8 `Class.implements` & `ImportDeclaration` & `ExportNamedDeclaration`
- **`implements`**: In Oxc, `class.implements: Vec<TSClassImplements>`. Each item has `expression: TSTypeName`. Slice `&source[imp.expression.span.start as usize..imp.expression.span.end as usize]` to match TS `type.expression.getText(sourceFile)` (which excludes `<T>` type arguments).
- **`ImportDeclaration`**:
  - `ImportDeclarationSpecifier::ImportDefaultSpecifier(s)` -> `s.local.name`
  - `ImportDeclarationSpecifier::ImportSpecifier(s)` -> `s.local.name` (NOT `s.imported`!)
  - `ImportDeclarationSpecifier::ImportNamespaceSpecifier(_)` -> skip (matches TS `:660-667`)
  - `isTypeOnly` -> `decl.import_kind == ImportOrExportKind::Type`
- **Re-exports (`export { a as b } from './mod'`)**:
  - `ExportNamedDeclaration` with `source.is_some()`: for each `spec` in `decl.specifiers`, push `ExportFact` with `name = spec.exported.name()`, `kind = "const"`, `source = Some(source.value)`, `location = span_to_location(spec.span)`.
- **TSX parsing**: `SourceType::from_path(path)` automatically enables `Language::TypeScript` + `LanguageVariant::Jsx` for `.tsx`, and `Language::TypeScript` (no JSX) for `.ts`. Note that `.d.ts` files are already filtered out by `isSourceFileName` (`:866`).
- **Parse error handling (`skippedFiles`)**: TS only pushes a file to `skippedFiles` when `project?.program.getSourceFile(file)` returns `undefined` (`:93-95`), NOT on recoverable syntax errors. In Rust, push to `skippedFiles` on file read errors (I/O / invalid UTF-8) or `ret.panicked == true`, while still walking recovered ASTs when `!ret.panicked`.
