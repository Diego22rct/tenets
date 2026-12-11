---
id: lang-009
title: Decide how tenets.config.ts expresses per-language rule thresholds and overrides
type: wayfinder:grilling
status: closed
assignee: diego
blocked_by: [lang-005]
---

## Question

Ticket 004 settled the config as `tenets.config.ts` via a typed `defineConfig()`, shape `{ rules, ignore, overrides }`, with a single ESLint-style `overrides` array for per-package monorepo settings, built-in defaults for every rule so the tool runs zero-config, and concrete numbers (50 LOC, complexity 10, nesting 4).

Those numbers were chosen for TypeScript. They do not transfer — Go's explicit error handling inflates cyclomatic complexity structurally, Java's ceremony inflates function length, Python's idiom is shorter than all of them.

Decide:
- **Does language become a dimension of config, or is it just another `overrides` matcher?** The existing `overrides` array matches on paths. `**/*.py` is a path matcher that happens to mean "Python" — is that sufficient, or does language deserve an explicit key so defaults can be language-aware without the user writing anything?
- **Do built-in defaults become per-language?** Zero-config is a settled property from Ticket 004. If a Go project's out-of-the-box complexity threshold is TypeScript's 10, zero-config produces noise instead of signal — which arguably breaks that property rather than upholding it.
- **How are rules that don't exist in a language configured?** Per lang-005 some rules won't port. Does configuring `yagni/unused-export` for Go error, warn, or silently no-op?
- **Precedence.** With language defaults, global `rules`, and path `overrides` all in play, state the resolution order explicitly. Ticket 004 deliberately avoided nested config files to keep this simple — don't reintroduce the complexity by another door.
- **Does the config file itself stay TypeScript?** A `tenets.config.ts` in a pure Go or Python repo requires Node tooling to even typecheck the config for a project that has no Node. Decide whether that is acceptable (it may well be — the CLI is already Node) or whether a neutral format is needed.

## Resolution (2026-09-15)

**`tenets` configuration supports both `tenets.config.json` and `tenets.config.ts/js`, introduces a dedicated `languages` dimension in `TenetsConfig`, and establishes a 4-tier precedence cascade.**

Decided:

- **Dual Config Formats:** `tenets` supports `tenets.config.json` alongside `tenets.config.ts` (and `.js`/`.mjs`). Pure Go, Python, Java, or C# repositories can author zero-dependency JSON configurations without Node toolchain/compiler setups, while TypeScript codebases retain typed `defineConfig()`. Zero-config remains the default.
- **Dedicated Language Dimension:** `TenetsConfig` adds a dedicated `languages` mapping:
  ```ts
  export interface TenetsConfig {
    rules?: Record<string, boolean | RuleSettings>;
    languages?: Partial<Record<Language, { rules?: Record<string, boolean | RuleSettings> }>>;
    ignore?: string[];
    overrides?: Array<{ files: string | string[]; rules: Record<string, boolean | RuleSettings> }>;
  }
  ```
  Tuning a rule for a specific language (e.g. Go complexity threshold) is explicit, semantic, and decoupled from path glob patterns.
- **Precedence Cascade:** When evaluating a rule for a given file and language, settings merge in the following order (later stages override earlier ones):
  1. Built-in language presets (`DEFAULT_LANGUAGE_PRESETS[lang]`)
  2. Root `rules` (user global defaults)
  3. Language-specific `languages[lang].rules` (user per-language settings)
  4. Path-specific `overrides` (user glob-matched rules applied last)
- **Permissive Activation & Fact Gating:** Explicitly enabling a preset-disabled rule (such as `yagni/single-impl-interface` in Java) cleanly turns it on. Rules execute over present facts; missing fact kinds produce zero findings cleanly without error or warning.
- **ADR Recorded:** Detailed rationale documented in [`docs/adr/0007-polyglot-config-schema-and-precedence.md`](../../docs/adr/0007-polyglot-config-schema-and-precedence.md).
