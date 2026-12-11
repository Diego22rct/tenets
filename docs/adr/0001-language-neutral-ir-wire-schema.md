# Language-Neutral IR and Wire Schema

## Status
Accepted

## Context
Following the decision in `lang-003` to parse non-TypeScript languages using native toolchain sidecars emitting normalized facts over stdout/IPC, `tenets` required a genuinely language-neutral fact schema. The existing `ParsedFacts` structure relied on JavaScript module mechanics (`ExportFact`, `ImportFact`, `DynamicImportFact`) and a closed union of TypeScript frameworks, which does not map cleanly onto Go, Java, Python, or C#. Furthermore, serializing raw token streams or ASTs across process boundaries would introduce severe performance and memory overhead.

## Decision
We redesigned the Intermediate Representation (IR) into a lightweight cross-language wire contract:
1. **Wire Envelope & Versioning**: Sidecars emit JSON with `{ "version": 1, "language": string, "files": [...] }`. The CLI acts as a tolerant reader (ignoring unrecognized fields) and marks scans as partial (`skippedFiles` and `isPartial: true`) only if a sidecar emits a major version higher than supported.
2. **Declarations & Visibility**: Replaced `ExportFact` with `DeclarationFact` featuring a 3-tier visibility enum (`public`, `internal`, `private`). Sidecars map language-specific visibility rules at parse time (Go capitalization, Python `_`/`__all__`, Java access modifiers, TypeScript `export`).
3. **Dependencies & References**: Split `ImportFact` into `DependencyFact` (`{ file, specifier, isExternal }` representing package/module boundaries) and a flat list of `referencedSymbols: string[]` per file, eliminating the need for complex AST symbol solvers for YAGNI rules.
4. **Invocable Units & Duplicate Detection**: Invocable units (`FunctionFact`) carry standard McCabe complexity and nesting depth computed by the sidecars. For duplication detection, sidecars normalize their token streams (stripping comments, literals, and identifier names) and precompute a cryptographic hash (`normalizedBodySignature: string`), keeping `dry/exact-duplicate` performant without serializing token streams over JSON.
5. **Framework Extensibility**: `FrameworkRole` retains a standardized closed vocabulary of semantic roles (`route-handler`, `controller`, `middleware`, `service`, `component`, `entry-point`, `model`) while opening `framework` to any string identifier (`django`, `spring`, `fastapi`, `gin`).
6. **Public Contract Stability**: `Finding` and `AnalysisResult` are preserved without breaking changes; optional additive fields (`language`, `languages`, `isPartial`) maintain full backward compatibility with `--format json` and `tenets install`.

## Consequences
- **Positive**: The wire schema is simple and idiomatic to emit from Python, Go, Java, and C# without complex variant typing.
- **Positive**: Wire transfer overhead remains minimal because token streams and ASTs are never serialized.
- **Positive**: All six local rules and the two YAGNI rules can run against the normalized facts without AST knowledge.
- **Negative**: Language-specific nuances in visibility (e.g. Java `protected` vs package-private) are coarsened into the 3-tier model (`internal`).
