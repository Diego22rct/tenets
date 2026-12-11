# Universal Rule Catalog and Per-Language Presets

## Status
Accepted

## Context
A major failure mode identified in prior art (e.g. typescript-eslint) was rule catalog fragmentation, where analyzers ended up maintaining parallel per-language rule IDs (e.g. `no-unused-vars` vs `@typescript-eslint/no-unused-vars`). With `tenets` expanding to Python, Go, Java, and C#, we needed to determine whether any of the eight v1 rules required per-language implementations or dropping, and how language-specific idioms (such as Go's `if err != nil` inflating cyclomatic complexity, Python/Go lacking `new` keywords, and Java enterprise conventions requiring single-implementation interfaces) are handled.

## Decision
1. **100% Universal Rule Core**:
   All 8 rules remain strictly universal implementations in `tenets` core. No rule is forked into per-language implementations.
   - `srp/function-length`, `srp/class-method-count`, `dry/exact-duplicate`, and `kiss/nesting-depth` operate identically across all languages.
   - `kiss/cyclomatic-complexity` uses standard McCabe counting across all languages, but applies a higher default threshold for Go (15 vs 10) to accommodate idiomatic `if err != nil` error propagation without noisy false alarms.
   - `yagni/unused-export` operates universally over `DeclarationFact` (`visibility === 'public'`) and `referencedSymbols`, filtering framework entry points.
2. **Semantic Normalization in Sidecars for DIP**:
   - `dip/direct-instantiation` remains universal over `CallFact.isNewExpression`.
   - Sidecars normalize language-appropriate direct instantiations:
     - TypeScript, Java, C#: `new ClassName(...)`
     - Go: Struct literals `&StructName{...}` and `StructName{...}` (excluding primitives and map/slice makes)
     - Python: Capitalized constructor calls `ClassName(...)` (excluding built-ins like `dict`, `list`, `set`)
3. **Ecosystem-Specific Enablement via Configuration Presets**:
   - `yagni/single-impl-interface` remains universal in code, but uses per-language config presets: enabled by default for TypeScript, Python, and Go; disabled by default (`'off'`) for Java and C# where single-implementation interfaces are standard idiomatic DI/Spring practice.
4. **Decoupled Applicability Ownership**:
   - Rules execute whenever their target facts exist. Rules do not hardcode language IDs, and adapters do not hardcode rule IDs. Differences in thresholds and default activation are governed exclusively by core configuration presets (formalized in `lang-009`).

## Consequences
- **Positive**: Zero rule catalog fragmentation. Rule IDs remain universal across all 5 ecosystems.
- **Positive**: Idiomatic patterns (Go error handling, Spring DI) are respected without compromising principle enforcement.
- **Negative**: Python direct instantiation detection based on capitalization is a heuristic that may miss lowercase factory/class calls or flag uppercase function calls.
