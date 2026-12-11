# Lightweight Core Symbol Index for Whole-Program Rules

## Status
Accepted

## Context
Two of tenets's eight rules require whole-program cross-file reasoning: `yagni/unused-export` (detecting declarations not referenced elsewhere) and `yagni/single-impl-interface` (counting interface implementations across the codebase). While the six local rules are answerable from a single file's syntax tree, whole-program rules risk dragging in heavy toolchain dependencies: LSP daemons, Roslyn `MSBuildWorkspace` (4-minute solution load times), or JavaSymbolSolver (requiring JDK 21 for jdtls).

## Decision
1. **Lightweight Core Index (Name-Based)**:
   - Tenets core constructs a lightweight in-memory symbol index by aggregating `DeclarationFact`s and `referencedSymbols: string[]` emitted by language sidecars.
   - Tenets does not spawn compiler daemons or run LSP symbol solvers.
   - Name collision approximations (where two declarations share the same identifier name across packages, potentially masking an unused declaration) are accepted as safe false-negatives; under-reporting is preferred to false alarms.
2. **Confidence and Noise Suppression**:
   - Whole-program rules maintain their fixed `confidence: 'medium'` rating.
   - False positives are suppressed by checking `FrameworkRole` entry-point metadata (e.g. controllers, route handlers, middleware) and filtering by `visibility === 'public'`.
3. **Single Unified Pass**:
   - Local rules and whole-program rules execute in the same single pass. Building the in-memory reference set from already-parsed facts takes less than 10ms, adding zero perceptible latency to local rules.
4. **Unified Rule Taxonomy**:
   - Rule IDs remain universal (`yagni/unused-export`, `yagni/single-impl-interface`). Rules inspect only the neutral fact schema, preventing rule ID forking (avoiding `yagni/unused-export-go`).

## Consequences
- **Positive**: Blazing fast execution; polyglot scans complete in seconds without heavy compiler workspace initialization.
- **Positive**: Zero toolchain dependencies for cross-file linking beyond the syntax sidecars.
- **Positive**: Unified rule catalog with consistent IDs and behavior across all supported languages.
- **Negative**: Dynamic reflection or identical symbol names across disjoint packages may cause occasional false negatives (undetected unused exports).
