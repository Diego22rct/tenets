---
id: lang-004
title: Redesign the IR into a genuinely language-neutral fact schema
type: wayfinder:grilling
status: closed
assignee: diego
blocked_by: [lang-002, lang-003]
---

## Question

`ParsedFacts` today is `FunctionFact`, `ClassFact`, `CallFact`, `ExportFact`, `ImportFact`, `DynamicImportFact`. Ticket 008 designed it as "language-agnostic", but two of those six are JS module mechanics and a third (`DynamicImportFact`) exists purely to stop Angular lazy-route false positives. It is TS-shaped and calling it neutral doesn't make it so.

Design the schema that actually is neutral. Concretely:

- **Visibility.** JS/TS uses `export`, Python uses convention (`_name`, `__all__`), Go uses capitalization, Java/C# use access modifiers. Is there one `visibility` concept the rules can read, or does the neutral fact carry a discriminated per-language payload?
- **Dependency.** `ImportFact` conflates "this file names that module" with "this symbol comes from there". Go imports packages, Python imports modules *and* rebinds names, Java imports classes. What survives as the neutral edge — file-to-file, symbol-to-symbol, or module-to-module?
- **Invocable unit.** `FunctionFact` currently carries `loc`, `nestingDepth`, `cyclomaticComplexity`, `statementCount`, `normalizedBodySignature`. Which of these are computable identically everywhere, and which need per-language definitions (Go's `if err != nil` inflating complexity; Java's boilerplate inflating length)?
- **`normalizedBodySignature`.** It is the whole basis of `dry/exact-duplicate`. Is it computed by the adapter (per-language normalization, comparable across languages by luck) or by the core from a neutral token stream? lang-002's findings on cross-language duplication detection bear directly here.
- **`frameworkRole`.** It hangs off facts inline (Ticket 008's decision). Does that survive when frameworks are open-ended rather than a closed union of four?
- **What breaks.** `Finding` and `AnalysisResult` are documented as a stable public contract consumed by `--format json` and `tenets install`. State exactly what changes and whether it forces a major version bump.

Prefer keeping the current shape where it genuinely generalizes — a redesign that renames things without changing what they can express is churn, not architecture.

### Amended 2026-08-26, after [Decide the parsing technology for non-TypeScript languages](lang-003-parsing-technology-decision.md) closed

The stakes changed. Sidecars now emit these facts **already normalized**, which makes this schema a **cross-language wire contract implemented four times independently**, in four different languages, by four programs — not an internal TypeScript interface. Add to the question:

- **Versioning and evolution.** A field added here must be added in four sidecars. Decide whether the schema carries an explicit version, and what a CLI does when a sidecar emits an older or newer one. [Decide how the language sidecars are distributed, built and versioned](lang-012-sidecar-distribution.md) owns the delivery side of this; the schema's own compatibility story is yours.
- **Expressibility in four languages.** The schema has to be natural to emit from Python, Go, Java and C#, not just consumable in TypeScript. Discriminated unions and optional fields — the obvious TypeScript answer to the visibility problem — are not equally cheap to produce in Go or Java. Weigh that when choosing between "one neutral `visibility` concept" and "a per-language payload".

Also settled and no longer open here: TypeScript's parsing engine does not change, so the TS adapter must be able to emit this schema from what `typescript/unstable/ast` already produces. That is a constraint on the design, not an open question.

## Resolution (2026-09-14)

**The IR is redesigned into a versioned, cross-language wire contract where sidecars emit normalized facts over JSON, replacing JS-specific module concepts with neutral declarations and dependencies.**

Decided:

- **Wire Envelope & Versioning:** Top-level payload `{ "version": 1, "language": string, "files": [...] }`. CLI operates as a tolerant reader (ignoring unknown/additional fields for forward compatibility) and marks files in `skippedFiles` with `isPartial: true` only if a sidecar emits a major version higher than supported.
- **Declarations & Visibility:** `ExportFact` is replaced with `DeclarationFact` (`{ id, file, name, kind, visibility, location, frameworkRole? }`) with a universal 3-tier visibility enum: `'public' | 'internal' | 'private'`. Each sidecar maps its native access conventions at parse time (Go capitalization, Python `_`/`__all__`, Java access modifiers, TypeScript `export`).
- **Dependencies & References:** `ImportFact` and `DynamicImportFact` are replaced by:
  - `DependencyFact` (`{ file, specifier, isExternal }`), representing package/module dependencies and whether they are external/stdlib vs local project code (enabling `yagni/single-impl-interface` without file path guessing).
  - A flat list of `referencedSymbols: string[]` per file, emitted by sidecars, enabling `yagni/unused-export` to check whether a public declaration is referenced anywhere without requiring heavy AST symbol solvers.
- **Invocable Unit Metrics & Duplication:** `FunctionFact` retains `loc`, `nestingDepth`, `cyclomaticComplexity`, and `statementCount`, computed identically by sidecars using standard structural definitions. Differences in language verbosity/idioms are handled via per-language rule thresholds in config ([lang-009](lang-009-per-language-config-schema.md)). For duplicate detection, each sidecar normalizes its own token stream (stripping comments, literals, and identifiers) and computes `normalizedBodySignature: string` (hash), avoiding massive token array serialization over IPC.
- **Framework Extensibility:** `FrameworkRole` keeps a closed, standardized semantic vocabulary for roles (`'route-handler' | 'controller' | 'middleware' | 'service' | 'component' | 'entry-point' | 'model'`) to preserve rule logic (e.g. entry-point filtering in YAGNI), while opening `framework` to an arbitrary string (`django`, `spring`, `fastapi`, `gin`).
- **Public Contract Stability:** `Finding` and `AnalysisResult` remain backwards-compatible. Optional additive fields (`language` on `Finding`, `languages` and `isPartial` on `AnalysisResult`, and relaxing `framework` to `string`) preserve compatibility with `--format json` and `tenets install` without requiring a major version bump.
- **ADR Recorded:** Detailed architectural trade-offs and rationale recorded in [`docs/adr/0001-language-neutral-ir-wire-schema.md`](../../docs/adr/0001-language-neutral-ir-wire-schema.md).
