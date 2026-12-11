---
id: lang-006
title: Design the LanguageAdapter seam and registry that replaces analyze.ts's direct TypeScript import
type: wayfinder:grilling
status: closed
assignee: diego
blocked_by: [lang-004]
---

## Question

Ticket 006 promised that "TS-specific parsing lives behind a `LanguageAdapter` seam so `src/core` never touches `ts.Node` directly". The first half held; the second didn't become a seam. `src/core/analyze.ts` imports `parseFiles`, `findSourceFiles`, `isSourceFileName` and `findProjectRoot` straight from `./adapter/typescript-adapter.js`. There is one adapter, hard-wired, and no `Language` type anywhere.

Design the real thing:

- **The interface.** What must every adapter provide? At minimum: which file extensions it claims, how it finds a project root, how it enumerates source files, how it produces neutral facts. Does it also own manifest discovery (`package.json` vs `go.mod` vs `pyproject.toml`) and framework detection, or are those separate layers above it?
- **Registration and discovery.** A static map in core, or an open plugin surface a third party can add to? Ticket 003's catalog is closed and Ticket 004's config has no plugin concept. The parent map lists "extensibility/plugin model" as unresolved fog — decide whether this map settles it or deliberately leaves it closed for now. Closed-and-honest beats a plugin API with one implementation.
- **Lifecycle.** Adapters may spawn processes (lang-003). Who owns startup, batching, and teardown, and what guarantees the seam makes about a run that dies partway. `skippedFiles` already exists as the precedent for partial failure.
- **File-to-adapter routing.** Extension-based is the obvious answer and it is wrong for at least `.h`, `.kt` vs `.kts`, and any repo where extension and content disagree. Decide the tie-break, and what happens to a file no adapter claims.
- **Where `findProjectRoot` goes.** It is TS-specific today (walks for `tsconfig.json`/`package.json`) but the *concept* — the monorepo root discovery from Ticket 001 — is cross-cutting. Adapter-owned or core-owned?

Constraint: the seam must be able to express the existing TypeScript adapter without contorting it. If it can't, the seam is wrong.

### Amended 2026-08-26, after [Decide the parsing technology for non-TypeScript languages](lang-003-parsing-technology-decision.md) closed

Two of this ticket's sub-questions are now partly answered, and one is sharper:

- **Lifecycle is deliberately NOT the seam's business.** Each adapter chooses its own transport and process model — one-shot batch, long-lived channel, or in-process. The seam's contract is the **fact schema**, nothing else. So the lifecycle question here narrows to: what must an adapter *document* about its cost and failure behavior, given the seam won't enforce it, and what does the core guarantee when an adapter dies mid-run?
- **The seam must express five adapters, one of which is in-process and four of which are subprocesses** in other languages. TypeScript keeps its current engine and stops being a special case; Python, Go, Java and C# are sidecar programs. Kotlin is out of scope. If the interface can't express both shapes without contortion, it is wrong.
- Still fully open and now the core of this ticket: registration/discovery, file-to-adapter routing, and where `findProjectRoot` lives.

## Resolution (2026-09-14)

**Established a formal `LanguageAdapter` seam with a static built-in registry in core, centralizing filesystem traversal and root discovery while giving each adapter failure isolation and an optional framework-detection hook.**

Decided:

- **Interface Definition:** Every adapter implements:
  ```ts
  export type Language = 'typescript' | 'python' | 'go' | 'java' | 'csharp';

  export interface LanguageAdapter {
    readonly id: Language;
    readonly extensions: readonly string[];
    readonly manifestFiles: readonly string[];
    isSourceFile(filePath: string): boolean;
    parseFiles(files: string[], projectRoot: string): Promise<ParsedFacts>;
    detectFrameworks?(projectRoot: string, facts: ParsedFacts): { primary?: string; frameworks: string[] };
  }
  ```
- **Division of Responsibilities:** Core centralizes common traversal logic: directory recursion, `.gitignore` parsing, default directory exclusions (`node_modules`, `.git`, `dist`, etc.), and project root discovery (walking upward for `.git` or any registered adapter's `manifestFiles`). Adapters own only extension claims, precise file filtering (`isSourceFile`), sidecar/engine invocation (`parseFiles`), and framework classification.
- **Registration & Discovery:** Static built-in registry in core (`Map<Language, LanguageAdapter>`) for the 5 target languages (`typescript`, `python`, `go`, `java`, `csharp`). Third-party dynamic plugin loading remains explicitly deferred as fog.
- **File Routing:** Files discovered during directory walks are matched by extension and verified via `adapter.isSourceFile(path)`. Unmapped files during directory scans are ignored; targeting a single unsupported file throws a CLI error.
- **Failure Isolation:** Core wraps `adapter.parseFiles` in a `try/catch`. If an adapter crashes or fails (e.g. toolchain missing or sidecar segfault), all files assigned to that language are routed to `skippedFiles`, `isPartial: true` is set on `AnalysisResult`, a warning diagnostic is output to stderr, and the scan continues for other languages.
- **TS Adapter Compatibility:** The TypeScript adapter implements this contract directly without contortion (keeping its TS7 engine, its existing framework detector, and its `.d.ts` exclusion predicate).
- **ADR Recorded:** Detailed architectural decisions documented in [`docs/adr/0002-language-adapter-seam-and-registry.md`](../../docs/adr/0002-language-adapter-seam-and-registry.md).
