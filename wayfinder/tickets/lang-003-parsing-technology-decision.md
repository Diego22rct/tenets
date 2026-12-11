---
id: lang-003
title: Decide the parsing technology for non-TypeScript languages
type: wayfinder:grilling
status: closed
assignee: diego
blocked_by: [lang-001, lang-002]
---

## Question

Given lang-001's landscape and lang-002's prior art: what actually parses Python, Go, Java/Kotlin and C# for `tenets`?

Decide:
- **One mechanism for all languages, or one per language?** A uniform tree-sitter layer buys a single integration path and a single failure mode, at the cost of depth. Per-language native toolchains buy fidelity and cost N integrations, N install requirements, N ways to break in CI.
- **Where the toolchain requirement lands.** The constraint is relaxed, not free: if analyzing Python needs Python, does `tenets` detect its absence and skip that language gracefully (there is precedent — `skippedFiles` already exists from the TS7 migration), hard-fail, or degrade to a shallower parse?
- **Does the existing TS adapter keep its own path?** It is already on TS7's spawned-binary RPC channel and it works. Does it get folded into whatever new mechanism wins, or stay a special case the seam has to tolerate? A seam that can't express its only existing implementation isn't a seam.
- **What is the boundary contract** — in-process function call, JSON over stdout, a long-lived RPC channel? Batching is a known trap here (TS7: ~14x penalty for per-file calls).

This decision constrains everything downstream: what facts the IR can even contain (lang-004), and therefore which rules are implementable universally (lang-005).

### Amended 2026-08-26, after the research closed

This is no longer a three-way pick. [Research the parsing-technology landscape…](lang-001-parsing-technology-landscape.md) found **no family answers all eight rules alone** — tree-sitter and toolchain-syntax parsing have no cross-file resolution; LSP has no control-flow or token-level surface. So the real question is **which composition**, and a second decision falls out of it that is now its own ticket: [Decide who resolves cross-file symbol references, and at what fidelity](lang-011-cross-file-symbol-resolution.md).

Scope this ticket to the **syntax source** — what produces the tree the six local rules read — and let that ticket own the whole-program half. Concrete findings to weigh, all in lang-001's Findings section: `web-tree-sitter` (WASM) is the only zero-toolchain option anywhere and sidesteps the batching trap entirely by being in-process, but `tree-sitter-java` is ~20 months stale on npm, `tree-sitter-c-sharp` is explicitly not feature-complete, and the only Kotlin grammar self-reports 61.2% structural match against JetBrains' PSI. `node-tree-sitter` native bindings have open Node 24 build failures — if tree-sitter wins, WASM is the runtime.

## Resolution (2026-08-26)

**Each language is parsed by its own native toolchain, running as a sidecar program that emits `tenets`'s neutral facts directly.**

Decided:

- **Mechanism: native toolchain per language.** Not tree-sitter. The install friction was already accepted as a standing preference; the research's counter-argument — that the real cost is four unrelated mechanisms with four bespoke schemas — is answered by the schema decision below, not by switching mechanism. Fidelity wins: `tree-sitter-c-sharp` is explicitly not feature-complete, `tree-sitter-java` is ~20 months stale, and grammar-level approximation was judged the wrong trade for a tool whose entire output is judgments about someone's code.
- **The boundary contract is the fact schema, not the transport.** Each adapter chooses how it talks to its toolchain — one-shot batch over stdout, a long-lived RPC channel, or in-process where the language allows. The seam guarantees nothing about lifecycle or performance, deliberately, because the research showed the batching trap takes a *different shape per toolchain* (`go list -compiled` uncached, jdtls workspace init, `MSBuildWorkspace` project load) and no single transport rule would fit all four. **Consequence to carry: each adapter must document its own lifecycle and cost characteristics, since the seam won't enforce them.**
- **Sidecars emit normalized neutral facts, not raw ASTs.** Each sidecar is a small program written in its own language that walks that language's AST and emits `tenets`'s fact schema — so AST knowledge lives where the AST does, and `tenets` holds **one** schema instead of four. This is the direct mitigation for the "four bespoke schemas `tenets` owns forever" cost that [Research the parsing-technology landscape…](lang-001-parsing-technology-landscape.md) flagged as the native path's real price.
- **TypeScript stops being a special case.** Under "native toolchain per language", TypeScript's native toolchain *is* the TypeScript compiler — which is already what the adapter runs on after the TS7 migration. So TS conforms to the new contract like any other adapter; **its parsing engine does not change and there is no second migration.** The seam's requirement from [Design the LanguageAdapter seam…](lang-006-language-adapter-seam.md) — that it must express the existing TS adapter without contorting it — holds by construction.
- **Kotlin is dropped from the target set** (see the map's Out of scope). The only tree-sitter grammar self-reports 61.2% structural match against JetBrains' PSI, and the native path (headless `kotlin-compiler-embeddable` + PSI) is under-documented outside Gradle. "Java/Kotlin" was one bullet on the map but two toolchains in reality. Target languages are now **TypeScript, Python, Go, Java, C#** — five adapters.
- **Degradation: skip, report, and declare the result partial.** A file or language that can't be parsed — missing toolchain, broken source, version skew — goes to `skippedFiles` (the existing mechanism from the TS7 migration), *and* the result declares explicitly that the pass was partial, so an agent consuming `--format json` can't mistake a partially-blind run for a clean one. No hard failure, no new exit code (Ticket 005's `0`/`1`/`2` contract stands). The exact shape of that declaration belongs to [Decide polyglot scan semantics…](lang-008-polyglot-scan-semantics.md), which already owns the `AnalysisResult` question.

**What this raises for downstream tickets:** the neutral fact schema is no longer an internal type — it becomes a **cross-language wire contract** implemented independently by four separate programs, so its stability and versioning matter far more than when it was one TypeScript interface. That lands on [Redesign the IR into a genuinely language-neutral fact schema](lang-004-language-neutral-ir.md). And four sidecar programs now have to reach the user's machine, which Ticket 007's plain-npm answer doesn't cover — a new ticket: [Decide how the language sidecars are distributed, built and versioned](lang-012-sidecar-distribution.md).
