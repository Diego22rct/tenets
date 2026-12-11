---
id: lang-010
title: Choose the pilot language and specify its adapter concretely
type: wayfinder:grilling
status: closed
assignee: diego
blocked_by: [lang-005, lang-006]
---

## Question

The architecture is only proven by one language specified concretely enough to hand off. Python, Go, Java and C# are the real targets after [Decide the parsing technology for non-TypeScript languages](lang-003-parsing-technology-decision.md) dropped Kotlin (map Out of scope); this ticket picks which goes first and writes its spec.

**Choose**, with the criterion stated, not assumed. Candidate tensions:
- *Python* — largest second-language audience, but the most dynamic, so the YAGNI/dead-code rules degrade the most.
- *Go* — cleanest AST story and a single canonical toolchain, but its idioms break the KISS thresholds hardest and it has no `new` for `dip/direct-instantiation` to fire on.
- *Java* — the ecosystem where SOLID carries the most cultural weight, so findings land best; also the heaviest toolchain, and the one where `yagni/single-impl-interface` fires on what is idiomatic house style rather than on a smell.
- *C#* — Roslyn is the best analysis API of the four, and the smallest overlap with this project's existing users.

A worthwhile criterion is which language **stresses the architecture most**, not which is easiest — a pilot that fits comfortably proves nothing about the seam.

**Then specify it**, enough that implementation needs no further decisions:
- Concrete parsing mechanism and invocation, per lang-003's decision.
- File discovery and project-root rules; what plays the role of `tsconfig.json`/`package.json`, and how monorepo roots are found.
- Fact extraction: exactly how each neutral fact from lang-004 is derived from this language's constructs, including the awkward ones — visibility, dependency edges, and `normalizedBodySignature`.
- Which rules from lang-005's classification actually run, with this language's thresholds.
- Framework detection for this language's ecosystem: manifest, import prefixes, path conventions, and the initial framework set — per lang-007's registration decision.
- Its failure modes: missing toolchain, unparseable file, version skew.

Implementation is out of scope (map Destination) — this ticket ends at a spec.

## Decision

Recorded in [ADR-0008: Go Pilot Language Adapter Specification](../../docs/adr/0008-go-pilot-language-adapter-spec.md).

1. **Pilot Language Choice**: **Go** was selected because it stresses the architecture from a compiled, structural, non-class perspective (receiver methods, implicit interfaces, capitalization-based visibility, struct literals for DIP, pervasive `if err != nil` complexity) while relying on a canonical, dependency-free standard library parser (`go/parser`, `go/ast`).
2. **Sidecar Invocation & Process Model**: Single batch invocation per scan via stdin JSON (`{ projectRoot, files }`) to stdout JSON (`Wire Envelope`), preventing OS command-line argument overflow.
3. **File Discovery & Root**: `extensions: ['.go']`, `manifestFiles: ['go.mod', 'go.work']`, automatic exclusion of `vendor/` directories, with project root resolved by searching for `go.mod`, `go.work`, or `.git`.
4. **Fact Extraction**:
   - `DeclarationFact`: `ast.FuncDecl` (functions), `ast.TypeSpec` (classes for structs, interfaces), `ast.ValueSpec` (consts). Visibility derived from `ast.IsExported(name)` and `internal/` package paths.
   - `ClassFact`: Maps Go `struct`s with receiver methods aggregated into `methodIds`. `implementsInterfaces` populated via idiomatic Go compile-time assertions (`var _ Interface = (*Struct)(nil)`); heavy compiler-driven type checking (`go/types`) is omitted to keep AST parsing sub-millisecond per file.
   - `CallFact`: Struct literals `&Struct{...}` / `Struct{...}` and `new(Struct)` marked as `isNewExpression: true`.
   - `FunctionFact`: LOC, McCabe complexity, nesting depth, and SHA-256 token-normalized `normalizedBodySignature`.
   - `DependencyFact` & `referencedSymbols`: Imports mapped with `isExternal` based on `go.mod` module path; AST identifier names collected for Core symbol table.
5. **Framework Detection**: Built-in descriptors for `gin`, `echo`, and `net-http`. Handlers detected via canonical signature inspection (`*gin.Context`, `echo.Context`, `(http.ResponseWriter, *http.Request)`) and tagged as `route-handler`; `func main()` in `package main` tagged as `entry-point`.
6. **Rule Presets**: Go preset raises `kiss/cyclomatic-complexity` threshold to 15. All other 7 rules run universally.
7. **Toolchain & Failure Modes**: Requires Go 1.18+ (for generics). Missing `go` executable is handled via `ENOENT` catch, moving Go files to `skippedFiles` with `isPartial: true` without crashing. Syntax errors are isolated per-file.
