---
id: rust-001
title: Design the Rust core engine architecture and in-process TypeScript parsing via oxc
type: wayfinder:grilling
status: closed
assignee: diego
blocked_by: []
---

## Question

Decide the architecture of the Rust core engine and in-process TypeScript/JavaScript parsing:

1. **Crate Workspace Structure**:
   - How should the Cargo workspace be organized (e.g., `tenets-cli` binary, `tenets-core` library/IR/symbol-index, `tenets-rules` rule implementations, `tenets-ts` oxc adapter)?
2. **CLI & Central Walking**:
   - How CLI arguments are parsed (`clap` with derive API) and how files are discovered and filtered using `ignore` (the `ripgrep` engine) respecting `.gitignore` and default exclusions.
3. **In-Memory Fact Representation**:
   - How the neutral facts (`DeclarationFact`, `ClassFact`, `FunctionFact`, `CallFact`, `DependencyFact`) from ADR-0001 are represented as idiomatic Rust structs with `serde`.
4. **TypeScript Parsing via oxc**:
   - How `oxc_parser` and `oxc_ast` parse `.ts`, `.tsx`, `.js`, `.jsx` in-process.
   - How TypeScript AST nodes are visited to extract declarations, receiver methods, complexity, and normalized body hashes without spawning external Node processes (replacing the TS7 RPC channel).
5. **Parallel Rule Execution**:
   - How the 8 universal rules execute across parsed facts using `rayon` for data parallelism.
   - How the Core Symbol Index (ADR-0004) is built and queried concurrently in Rust.

Implementation is out of scope (map Destination) — this ticket ends at an architectural spec.

## Decision

Recorded in [ADR-0010: Rust Core Engine Architecture and In-Process TypeScript Parsing via oxc](../../docs/adr/0010-rust-core-engine-and-oxc-ts-parser.md).

1. **Modular 4-Crate Workspace**:
   - `tenets-cli`: Binary crate with `clap` CLI flags, terminal rendering (`colored`/`comfy-table`), JSON output, and exit codes.
   - `tenets-core`: Foundational library containing neutral fact structs, `LanguageAdapter` trait, `SymbolIndex` table, framework descriptors, and multithreaded directory walking via the `ignore` crate.
   - `tenets-rules`: Universal rules library defining the decoupled `Rule` trait (`evaluate(&self, ctx: &RuleContext) -> Vec<Finding>`) and hosting the 8 universal rules.
   - `tenets-ts`: In-process TypeScript parser implementing `LanguageAdapter` via `oxc_parser` and `oxc_semantic`.
2. **In-Process oxc Parsing**:
   - Uses `oxc_allocator` memory arenas and `oxc_parser` to parse `.ts`, `.tsx`, `.js`, `.jsx` in-process without any Node subprocess or RPC channels.
   - Leverages `oxc_semantic` for sub-millisecond scope, symbol declaration, and reference resolution.
   - Extracts all neutral facts: `DeclarationFact` (visibility mapped from exports), `ClassFact` (methods and interfaces), `FunctionFact` (McCabe complexity, nesting, and SHA-256 normalized body signatures), `CallFact` (`new` instantiations), and `DependencyFact`.
3. **Concurrency via Rayon & Ignore**:
   - `ignore::WalkBuilder` discovers files and applies `.gitignore` in parallel.
   - `tenets-ts` parses files concurrently across CPU cores using `rayon` (`files.par_iter().map(...)`).
   - `tenets-rules` evaluates universal rules in parallel across files with Rayon `par_iter()`, thread-safely collecting findings.
4. **Public JSON Parity**:
   - All public types use `#[serde(rename_all = "camelCase")]` ensuring 100% field-level compatibility with external tools, `--format json`, and `tenets install` AI agent guidance.
