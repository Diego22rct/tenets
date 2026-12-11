---
id: lang-005
title: Decide which of the eight v1 rules stay universal and which need per-language implementations
type: wayfinder:grilling
status: closed
assignee: diego
blocked_by: [lang-004, lang-011]
---

## Question

The v1 catalog (Ticket 003) is: `srp/function-length`, `srp/class-method-count`, `dip/direct-instantiation`, `dry/exact-duplicate`, `kiss/cyclomatic-complexity`, `kiss/nesting-depth`, `yagni/unused-export`, `yagni/single-impl-interface`. Against the neutral IR from lang-004, classify every one of them:

- **Universal** — one implementation over neutral facts, correct in all five languages.
- **Universal with per-language parameters** — same logic, different thresholds or different counted constructs.
- **Per-language** — the semantics genuinely differ and it needs N implementations.
- **Doesn't port** — drop it for the new languages and say so.

Specific known trouble to rule on:
- `yagni/unused-export` presumes a module-export graph. In Go, an exported identifier unused *outside its package* is a different question from unused *in the module*; Java's `public` on a library class is not dead code; Python's dynamic access defeats static reachability more thoroughly than TS's dynamic `import()` did. The TS version already needed a `DynamicImportFact` escape hatch.
- `yagni/single-impl-interface` is idiomatic *advice* in TS and idiomatic *practice* in Java/Spring and C#. The same finding is a violation in one ecosystem and the house style in another.
- `dip/direct-instantiation` fires on `new`. Go has no `new` in that sense — it has struct literals and constructor functions. Python instantiates by calling the class, indistinguishable syntactically from any other call.
- `kiss/cyclomatic-complexity` counts branches. Go's explicit error handling structurally inflates it; a threshold of 10 may be meaningless there.

Also decide **who owns a rule that only some languages support**: does the rule declare which languages it applies to, does the adapter declare which rules it can feed, or does the core skip rules whose required facts are absent? That answer shapes the seam in lang-006.

Output: the classified catalog plus, for each per-language rule, the shape its per-language part takes.

## Resolution (2026-09-15)

**All eight v1 rules remain 100% universal in core over neutral facts; zero rules require parallel per-language implementations, with language-specific idioms handled via sidecar normalization or configuration presets.**

Decided:

- **Rule Classification:**
  - **Universal (6 rules):**
    - `srp/function-length`: Universal over `FunctionFact.loc`
    - `srp/class-method-count`: Universal over `ClassFact.methodIds`
    - `dry/exact-duplicate`: Universal over `FunctionFact.statementCount` & `normalizedBodySignature`
    - `kiss/nesting-depth`: Universal over `FunctionFact.nestingDepth`
    - `kiss/cyclomatic-complexity`: Universal in logic; per-language default threshold (default 15 for Go to account for `if err != nil`, 10 for TS/Python/Java/C#)
    - `yagni/unused-export`: Universal over `DeclarationFact` (`visibility === 'public'`) and `referencedSymbols` from the lightweight index
  - **Universal with Sidecar Semantic Mapping (1 rule):**
    - `dip/direct-instantiation`: Universal over `CallFact.isNewExpression`. Sidecars normalize language-specific instantiations (`new Foo()` in TS/Java/C#; struct literals `&Foo{}` in Go; capitalized `Foo()` excluding built-ins in Python).
  - **Universal with Ecosystem Configuration Gating (1 rule):**
    - `yagni/single-impl-interface`: Universal over `ClassFact.implementsInterfaces` and `DependencyFact.isExternal`. Enabled by default in TS, Python, and Go; disabled by default (`'off'`) in Java and C# where single-implementation interfaces are standard idiomatic DI/Spring practice (configurable in `tenets.config.ts`).
- **Rule Applicability Ownership:** Rules execute over fact presence rather than hardcoded language conditionals. Differences in thresholds and default activation states are owned by core configuration presets (formalized in [lang-009](lang-009-per-language-config-schema.md)).
- **ADR Recorded:** Detailed architectural decisions documented in [`docs/adr/0005-universal-rule-catalog-and-presets.md`](../../docs/adr/0005-universal-rule-catalog-and-presets.md).
