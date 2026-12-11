---
id: lang-007
title: Decide whether framework detection gates rules or stays metadata, and how a framework is registered
type: wayfinder:grilling
status: closed
assignee: diego
blocked_by: [lang-005]
---

## Question

Today `Framework` is a closed union of four (`angular | nestjs | hono | nextjs`) and `FrameworkRole` is a closed union of fourteen roles. Detection sets `frameworkRole` on facts and surfaces a display name — but **no rule reads it**. Framework awareness is currently decoration.

The map's destination covers frameworks as a first-class axis, so decide:

- **Does framework gate or tune rules?** Three positions, and they cost very differently:
  - *Metadata only* (status quo): the catalog stays universal, framework is context for the human.
  - *Tuning*: framework adjusts thresholds and suppresses known false positives (the `yagni/single-impl-interface` barrel-import and Angular lazy-route fixes already in the repo are exactly this, hardcoded).
  - *Gating*: frameworks contribute their own rules — Spring field injection as a DIP violation, Django fat models as SRP, ASP.NET controller bloat. This makes the catalog framework-dimensioned, on top of language-dimensioned from lang-005.
- **How is a framework registered?** The closed unions cannot survive an open framework set. Does a framework become data (a detection descriptor: manifest dependencies, import prefixes, path conventions, role signals), or code? Detection today is hand-written `if` chains over `package.json` deps and import-source prefixes — a descriptor would collapse most of that.
- **Who owns a framework — the language adapter or a layer above?** Spring is Java-only, but "web route handler" as a *role* is not language-specific. Decide whether `FrameworkRole`'s role vocabulary stays a shared closed list or goes open per framework.
- **Multiple frameworks in one project.** `detectProjectFrameworks` already returns an array and arbitrarily calls `frameworks[0]` the primary. If frameworks gate rules, that arbitrariness becomes a correctness bug, not a display quirk.

Decide the cheapest position that satisfies the destination. "Frameworks are first-class" does not automatically mean "frameworks ship rules".

## Resolution (2026-09-15)

**Frameworks are registered as declarative `FrameworkDescriptor` data contracts providing false-positive tuning and role classification; frameworks do not ship bespoke rules, roles attach per-fact, and role vocabulary remains standardized.**

Decided:

- **Architectural Role:** Framework awareness is for **tuning and false-positive suppression**, not rule gating. Frameworks do not contribute bespoke rules (avoiding an explosive language $\times$ framework rule matrix); instead, detection assigns standardized `FrameworkRole`s to facts, allowing universal rules (such as `yagni/unused-export`) to suppress false positives on entry points, controllers, and routes.
- **Declarative Registration:** Frameworks are registered as data descriptors:
  ```ts
  export interface FrameworkDescriptor {
    id: string;
    displayName: string;
    language: Language;
    manifestDependencies: readonly string[];
    importPrefixes: readonly string[];
    pathPatterns?: readonly string[];
  }
  ```
  A shared engine in core checks manifest dependencies across ecosystems (`package.json`, `go.mod`, `pyproject.toml`, `pom.xml`, `.csproj`) and import specifiers against descriptors, replacing hardcoded procedural `if` chains.
- **Standardized Role Taxonomy:** Descriptors are partitioned by language, but `FrameworkRole.role` remains a standardized, closed semantic vocabulary across all frameworks (`route-handler`, `controller`, `middleware`, `service`, `component`, `entry-point`, `model`).
- **Fact-Scoped Multi-Framework Co-existence:** In polyglot codebases or monorepos, multiple frameworks co-exist without conflict because roles attach directly to individual facts. `AnalysisResult.frameworks: string[]` reports all detected frameworks, terminal output lists all of them, and the legacy singular `framework` property is preserved as a backward-compatible display fallback.
- **ADR Recorded:** Detailed rationale documented in [`docs/adr/0006-declarative-framework-descriptors.md`](../../docs/adr/0006-declarative-framework-descriptors.md).
