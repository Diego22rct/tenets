# Rust Core Engine Architecture and In-Process TypeScript Parsing via oxc

## Status
Accepted

## Context
Following the decision to rewrite the `@diego22rct/tenets` core analyzer in Rust for extreme performance and standalone binary capability, we need to establish the crate architecture of the Rust engine, the data-parallel execution model, and the native TypeScript/JavaScript parsing strategy.

The existing Node CLI relied on an RPC channel to a spawned TS7 native compiler binary for TypeScript parsing, incurring IPC latency and memory overhead. Rewriting the core in Rust allows us to eliminate this subprocess boundary for TypeScript/JavaScript, parsing ASTs in-process at hundreds of MB/s while retaining the established language-neutral IR ([ADR-0001](0001-language-neutral-ir-wire-schema.md)) and universal rules ([ADR-0005](0005-universal-rule-catalog-and-presets.md)).

## Decision

### 1. Modular 4-Crate Cargo Workspace
We structure the engine as a modular Cargo workspace with explicit domain boundaries:
- **`tenets-cli`**: Binary crate. Parses CLI flags via `clap` (derive API), provides terminal rendering (colored summary tables, syntax highlights) and compact JSON formatting, and enforces exit code semantics (0/1/2).
- **`tenets-core`**: Foundation library crate. Defines:
  - Language-neutral fact structs (`DeclarationFact`, `ClassFact`, `FunctionFact`, `CallFact`, `DependencyFact`, `Location`, `Visibility`).
  - The `LanguageAdapter` trait and core registry.
  - Multithreaded directory walking via the `ignore` crate (ripgrep engine) respecting `.gitignore` and default exclusions (`node_modules`, `vendor`, `dist`, `.git`).
  - The in-memory `SymbolIndex` for cross-file linking ([ADR-0004](0004-lightweight-core-symbol-index.md)).
  - Declarative framework detection and role classification ([ADR-0006](0006-declarative-framework-descriptors.md)).
- **`tenets-rules`**: Rule implementation library crate.
  - Exposes the `Rule` trait:
    ```rust
    pub trait Rule: Send + Sync {
        fn id(&self) -> &'static str;
        fn principle(&self) -> Principle;
        fn default_severity(&self) -> Severity;
        fn evaluate(&self, ctx: &RuleContext) -> Vec<Finding>;
    }
    ```
  - Houses the 8 universal rules operating strictly against `tenets-core` facts.
- **`tenets-ts`**: In-process TypeScript and JavaScript parser.
  - Implements `LanguageAdapter` for `.ts`, `.tsx`, `.js`, `.jsx`, `.mjs`, `.cjs`.
  - Integrates `oxc_parser`, `oxc_allocator`, and `oxc_semantic`.

### 2. In-Process TypeScript Parsing via oxc
- `tenets-ts` parses files in-process using `oxc_parser::Parser` with memory arena pooling (`oxc_allocator::Allocator`).
- Uses `oxc_semantic` to resolve symbol declarations, lexical scopes, and identifier references in <1ms per file.
- Fact extraction:
  - **`DeclarationFact`**: Extracted from exported/top-level `FunctionDeclaration`, `ClassDeclaration`, `VariableDeclaration`, `TSTypeAliasDeclaration`, `TSInterfaceDeclaration`, `TSEnumDeclaration`. Exported nodes map to `Visibility::Public`; unexported to `Visibility::Internal`.
  - **`ClassFact`**: Extracted from `ClassDeclaration` and `ClassExpression`, aggregating `method_ids` and `implements_interfaces`.
  - **`FunctionFact`**: Extracted from function and method declarations/expressions. Computes LOC from spans, McCabe cyclomatic complexity (branch counting), nesting depth, and precomputes SHA-256 token-normalized `normalized_body_signature`.
  - **`CallFact`**: `NewExpression` sets `is_new_expression: true`.
  - **`DependencyFact` & `referenced_symbols`**: Imports mapped from `ImportDeclaration` with `is_external` determined by path prefixes; all identifier references collected for the `SymbolIndex`.

### 3. Concurrency and Parallel Execution Model (Rayon)
- **Directory Discovery**: `ignore::WalkBuilder` scans directories and applies `.gitignore` filters concurrently across threads.
- **Parallel AST Parsing**: Files routed to `tenets-ts` are parsed concurrently across all available CPU cores using `rayon` (`files.par_iter().map(...)`).
- **Parallel Rule Evaluation**: Once facts are collected into `WorkspaceFacts` and the `SymbolIndex` is populated, `tenets-rules` evaluates all 8 universal rules in parallel across files using Rayon `par_iter()`. Findings are aggregated thread-safely.
- Global density score (`findings / KLOC`) is computed centrally over the aggregated findings.

### 4. Stable JSON Output Compatibility
All public types in `tenets-core` (`Finding`, `AnalysisResult`, `Location`) are annotated with `#[serde(rename_all = "camelCase")]`. This guarantees 100% schema and naming parity with the previous Node CLI output for `--format json` and AI agent guidance (`tenets install`).

## Consequences
- **Positive**: Blazing speed: in-process `oxc` parsing and `rayon` data parallelism allow analyzing tens of thousands of TypeScript files in sub-second times.
- **Positive**: Zero Node subprocess latency or TS7 IPC serialization overhead for TypeScript analysis.
- **Positive**: Clean separation of concerns: `tenets-rules` and `tenets-core` remain 100% decoupled from the CLI transport and parser implementation details.
- **Positive**: Full backward compatibility for external consumers and AI agents via camelCase Serde serialization.
- **Negative**: Adds Rust build prerequisites (`cargo`, Rust toolchain) for compiling the engine from source, managed via prebuilt distribution in `rust-003`.
