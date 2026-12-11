---
id: lang-011
title: Decide who resolves cross-file symbol references, and at what fidelity
type: wayfinder:grilling
status: closed
assignee: diego
blocked_by: [lang-003]
---

## Question

Both research tickets landed independently on the same crux, and neither the parsing-technology ticket nor the IR ticket owns it.

The eight rules split cleanly in two. Six are **purely local** — function length, class method count, nesting depth, cyclomatic complexity, duplicate hashing, direct instantiation — answerable from one file's syntax tree. Two are **whole-program**: `yagni/unused-export` ("is this referenced anywhere else") and `yagni/single-impl-interface` ("how many implementations exist"). Today the TypeScript adapter answers both by parsing every file in the project and diffing exports against imports — a hand-built symbol index in all but name, already patched once with `DynamicImportFact` to stop Angular lazy-route false positives.

[Research the parsing-technology landscape…](lang-001-parsing-technology-landscape.md) found no parsing family closes this on its own: tree-sitter and toolchain-syntax parsing have no name resolution or cross-file linking at all; LSP has `references`/`implementation` and nothing else we need. [Research how comparable polyglot analyzers split…](lang-002-polyglot-analyzer-prior-art.md) found that *every* surveyed tool left visibility and cross-file dependency per-language — Semgrep, the tool built for maximum reuse, has no visibility concept whatsoever.

Decide:

- **Does `tenets` own a symbol index?** Build a lightweight, language-neutral export/reference table from the facts the adapters already produce — cheap, uniform, and knowingly approximate — or delegate resolution to something that actually resolves (LSP `references`, `go/packages` type-checking, JavaSymbolSolver, Roslyn `MSBuildWorkspace`), paying the costs lang-001 documented (10–15s `go list`, 4-minute solution loads, JDK 21 for jdtls).
- **Or does the fidelity bar drop?** These two rules are already the lowest-confidence in the catalog. Options include running them only where resolution is cheap and trustworthy, downgrading their confidence in languages where it isn't, or dropping them for new languages and saying so out loud. Ticket 003 already set fixed per-rule confidence levels — this is the mechanism to use if the answer is "run it, but trust it less."
- **Is it one decision or per-language?** A hand-built index is uniform by construction; delegation is inherently N different mechanisms with N different costs. A hybrid — own index by default, delegate where a toolchain happens to be present — is the third option and the most expensive to design.
- **What does the answer cost the six local rules?** If resolution demands a whole-project load, the cheap rules pay for the expensive ones on every run. Decide whether the two tiers share one pass or are separable.

Watch the failure mode [Research how comparable polyglot analyzers split…](lang-002-polyglot-analyzer-prior-art.md) flagged for exactly this: typescript-eslint's optional-capability escape hatch, in the smallest-gap case that exists, still forked the rule catalog into parallel per-language rule IDs. Whatever is decided here should say explicitly how it avoids `yagni/unused-export` and `yagni/unused-export-for-go` becoming two rules.

## Resolution (2026-09-14)

**`tenets` core builds a lightweight in-memory name index from neutral `DeclarationFact`s and `referencedSymbols`, running whole-program rules in the same unified pass without spawning heavy compiler daemons.**

Decided:

- **Resolution Mechanism:** Core owns a lightweight in-memory symbol table constructed by aggregating `DeclarationFact` declarations and `referencedSymbols: string[]` from sidecars. Tenets deliberately does not delegate cross-file resolution to heavy compiler models (Roslyn `MSBuildWorkspace`, jdtls, or `go/packages` type-checking), avoiding multi-minute workspace loading and heavy JDK/LSP dependencies. Name-collision approximations (which can cause false negatives by masking unused exports) are accepted as a conscious design trade-off to prioritize speed and low false-positive noise.
- **Confidence Rating:** Whole-program rules (`yagni/unused-export`, `yagni/single-impl-interface`) retain their fixed `confidence: 'medium'` rating. Noise and false positives are suppressed at parse time by sidecars tagging `FrameworkRole` entry points (controllers, routes, handlers) and enforcing `visibility === 'public'`.
- **Single Unified Pass:** Local rules and whole-program rules execute within the same single pass. Building the in-memory lookup set from already-parsed facts takes less than 10ms, imposing zero perceptible overhead on the 6 local rules.
- **Universal Rule IDs:** Rule IDs remain unified across all languages (`yagni/unused-export`, `yagni/single-impl-interface`). Rules inspect only the neutral fact schema, preventing rule ID fragmentation and avoiding parallel per-language rule variants.
- **ADR Recorded:** Detailed rationale documented in [`docs/adr/0004-lightweight-core-symbol-index.md`](../../docs/adr/0004-lightweight-core-symbol-index.md).
