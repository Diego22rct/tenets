# Sidecar Distribution, Toolchain Lifecycle, and Polyglot Governance

## Status
Accepted

## Context
With the decision in `lang-003` to parse non-TypeScript languages via native toolchain sidecars emitting normalized facts, and the concrete Go pilot specification in `lang-010` ([ADR-0008](0008-go-pilot-language-adapter-spec.md)), we must settle how `@diego22rct/tenets` delivers, executes, and versions sidecars across platforms.

Specifically, we must resolve:
1. Whether to distribute sidecar source scripts or cross-compiled native binaries.
2. Whether sidecars are bundled in the npm package or downloaded on demand.
3. How wire schema compatibility is versioned and enforced.
4. Toolchain minimum versions and pre-flight detection.
5. How `tenets`'s own repository and CI test multi-language sidecars without imposing massive local setup friction on contributors.

## Decision

### 1. In-Package Source Script Distribution
- Sidecars are distributed as **source scripts packaged directly inside the npm package** (located at `dist/sidecars/<language>/...`).
- Sidecar scripts are lightweight (each is ~300–800 lines of source code; total uncompressed footprint across all 4 languages is < 200 KB).
- Executed via native toolchain commands:
  - **Go**: `go run ./dist/sidecars/go/main.go` (Go's internal build cache makes subsequent runs near-instant, ~20–50ms).
  - **Python**: `python3 dist/sidecars/python/main.py` (or `python`).
  - **Java**: `java dist/sidecars/java/Main.java` (using JDK 11+ single-file source launch).
  - **C#**: `dotnet run --project dist/sidecars/csharp/` (or single-file C#).
- Precompiled binaries are rejected: they would bloat the npm package from <1 MB to 50+ MB, require managing 6+ OS/architecture binary targets per compiled language, or force post-install scripts that break in locked-down CI environments.
- On-demand fetching is rejected: it would introduce network dependencies, cache directory management, and failure modes in air-gapped CI environments.

### 2. Atomic Versioning by Construction
- Because sidecar source files are distributed directly inside the `@diego22rct/tenets` npm package, **sidecar versioning is atomic with the CLI release by construction**.
- Drift between the CLI and the sidecars is impossible in production.
- The wire envelope's `{ "version": 1 }` field provides forward defense: if an unexpected version skew occurs, the Core adapter marks the pass as partial (`isPartial: true`, `skippedFiles`) and emits a warning to stderr.

### 3. Minimum Toolchain Versions & Lazy Pre-Flight Probing
The minimum toolchain requirements are:
- **Go**: 1.18+ (required for generic syntax parsing in `go/parser`).
- **Python**: 3.9+ (required for AST node enhancements).
- **Java**: JDK 11+ (required for JEP 330 single-file source execution).
- **C#**: .NET 8.0+ SDK.

**Pre-flight Probing**:
- Probing is **lazy**: `<binary> --version` is probed once only when files claiming that language are encountered during a scan.
- Probe results are cached in-memory for the duration of the CLI process.
- If the binary is missing (`ENOENT`) or older than the required minimum version:
  - The adapter skips running the sidecar.
  - All files for that language are routed to `skippedFiles`.
  - `AnalysisResult.isPartial` is set to `true`.
  - An actionable, human-readable diagnostic is printed to `stderr` (e.g. `"Go toolchain (1.16) is older than the required 1.18+; skipping Go analysis"`).
  - Exit code remains 0 or 1 based on findings from remaining languages.

### 4. Polyglot Repository Governance & CI Strategy
- The `tenets` repository officially becomes polyglot in source management: sidecar source files live under `src/sidecars/<language>/` alongside `src/core/`.
- **Core Rule Tests**: All 8 universal rule tests in `vitest` operate purely against normalized, in-memory `ParsedFacts` objects. They require zero external toolchains and run 100% in-process.
- **Adapter Integration Tests**: Integration tests (e.g. `go-adapter.test.ts`) test real file parsing against sample fixtures. On local developer machines, these tests conditionally skip if the toolchain is absent (`describe.skipIf(!hasGoToolchain)`), ensuring TypeScript contributors can run `npm test` without installing Go, Python, Java, or .NET.
- **GitHub Actions CI**: CI runs a matrix of jobs using official toolchain setup actions (`actions/setup-go`, `actions/setup-python`, `actions/setup-java`, `actions/setup-dotnet`), ensuring 100% integration test coverage across all supported ecosystems before merging.

### 5. Agent Guidance Compatibility (`tenets install`)
- `tenets install` creates and updates `AGENTS.md` and `CLAUDE.md` with instructions to run `npx @diego22rct/tenets [path]`.
- The guidance remains universal: it refers to severity tiers, the `--fail-on` threshold, and false-positive issue reporting without language-specific conditional text.

## Consequences
- **Positive**: Zero binary distribution matrix and zero npm package bloat (<200 KB increase).
- **Positive**: Full offline and air-gapped CI support with zero network requests during analysis.
- **Positive**: Toolchain-conditional test execution maintains low barrier to entry for TypeScript contributors while CI matrix guarantees full polyglot verification.
- **Positive**: Atomic versioning completely eliminates version skew and cache poisoning risks.
- **Negative**: The first execution of a compiled source sidecar (`go run`, `dotnet run`) incurs a 200–400ms compilation delay, mitigated on subsequent runs by native compiler caching.
