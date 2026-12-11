# Polyglot Configuration Schema and Precedence Cascade

## Status
Accepted

## Context
In Ticket 004, the configuration schema was designed exclusively as `tenets.config.ts` via a typed `defineConfig()` helper with `{ rules, ignore, overrides }`. In a polyglot repository containing non-Node ecosystems (e.g. Go, Python, Java, or C#), requiring `tenets.config.ts` forces projects with no existing Node development toolchain to maintain a TypeScript compiler setup simply to configure `tenets`. Furthermore, because different languages have distinct natural syntactic densities (e.g. Go's cyclomatic complexity, Java's single-implementation interfaces), configuration must express per-language settings cleanly without forcing users to author fragile path glob patterns (`**/*.go`).

## Decision
1. **Dual Config Formats (JSON + TS/JS)**:
   - Tenets supports `tenets.config.json` alongside `tenets.config.ts` (and `tenets.config.js`/`.mjs`).
   - Pure Go, Python, Java, or C# repositories can author declarative JSON configuration without Node toolchain dependencies.
   - TypeScript projects retain full type-safety and autocompletion using `defineConfig()` in `tenets.config.ts`.
   - Zero-config remains the default: if no configuration file exists, `tenets` runs purely on built-in presets.
2. **Dedicated Language Dimension**:
   - `TenetsConfig` adds a dedicated `languages` mapping:
     ```ts
     export interface TenetsConfig {
       rules?: Record<string, boolean | RuleSettings>;
       languages?: Partial<Record<Language, { rules?: Record<string, boolean | RuleSettings> }>>;
       ignore?: string[];
       overrides?: Array<{ files: string | string[]; rules: Record<string, boolean | RuleSettings> }>;
     }
     ```
3. **Four-Tier Precedence Cascade**:
   - When evaluating a rule for a given file and language, settings resolve in the following order (later steps override earlier ones):
     1. Built-in language presets (`DEFAULT_LANGUAGE_PRESETS[lang]`)
     2. Root `rules` (user global defaults)
     3. Language-specific `languages[lang].rules` (user per-language settings)
     4. Path-specific `overrides` (user glob-matched rules applied last)
4. **Permissive Activation & Fact Gating**:
   - Explicitly configuring a preset-disabled rule (e.g. enabling `yagni/single-impl-interface` in Java) cleanly activates the rule.
   - Rules execute over available facts; absent fact kinds yield zero findings without failing or emitting warnings.

## Consequences
- **Positive**: Non-TypeScript projects can configure `tenets` using standard JSON with zero build/compiler prerequisites.
- **Positive**: Per-language tuning (such as adjusting Go complexity thresholds) is concise, typed, and decoupled from path structures.
- **Positive**: Clear, deterministic configuration precedence eliminates ambiguity in polyglot monorepos.
- **Negative**: Supporting both JSON and TS/JS formats requires maintaining two configuration loader paths in core.
