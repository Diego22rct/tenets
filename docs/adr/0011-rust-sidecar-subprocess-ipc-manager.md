# Rust Sidecar Subprocess Manager, JSON IPC Transport, and Failure Isolation

## Status
Accepted

## Context
Following the decision to rewrite the `@diego22rct/tenets` core analyzer in Rust ([ADR-0010](0010-rust-core-engine-and-oxc-ts-parser.md)) and the Go pilot language adapter specification ([ADR-0008](0008-go-pilot-language-adapter-spec.md)), the Rust core must manage the execution lifecycle of external language sidecars (starting with the Go pilot, and later Python, Java, C#).

We must specify how the Rust engine launches sidecars, streams data across process boundaries, probes native toolchains, and isolates crashes or timeouts without crashing polyglot scans.

## Decision

### 1. `SidecarRunner` with Piped Stdio Streaming
- A reusable `SidecarRunner` abstraction in `tenets-core` manages subprocess spawning, I/O streaming, and lifecycle monitoring.
- **Process Spawning**: Uses `std::process::Command` configuring piped `stdin`, `stdout`, and `stderr`.
- **Zero-Disk Streaming**:
  - The request payload `{ "projectRoot": String, "files": Vec<PathBuf> }` is serialized directly into `child.stdin`.
  - The Wire Envelope response (`{ "version": 1, "language": String, "files": [...], "skippedFiles": [...] }`) is streamed and deserialized directly from `child.stdout` using `serde_json::from_reader(stdout)`.
  - Eliminates disk temporary files and prevents buffer allocation overhead in memory.

### 2. Lazy Toolchain Probing and In-Memory Caching
- Toolchain availability is probed **lazily**: `<binary> --version` (or `go version`) executes once only when source files of that language are discovered in the target workspace.
- Probing results are cached in-memory across the analysis run using `std::sync::OnceLock` or a thread-safe cache.
- Minimum version requirements are verified:
  - **Go**: 1.18+ (required for generic syntax parsing in `go/parser`).
  - **Python**: 3.9+ (required for modern AST nodes).
  - **Java**: JDK 11+ (required for single-file source launch).
  - **C#**: .NET 8.0+ SDK.
- If a toolchain is missing (`io::ErrorKind::NotFound`) or outdated:
  - An actionable diagnostic is written to `stderr` (e.g. `"warning: Go toolchain ('go') not found in PATH; skipping Go analysis"`).
  - All files for that language are routed to `AnalysisResult.skipped_files`.
  - `AnalysisResult.is_partial` is set to `true`.
  - The CLI does not abort; remaining languages (such as in-process TypeScript) proceed to completion.

### 3. Go Pilot Sidecar Invocation & Execution Strategy
- The `GoLanguageAdapter` delegates execution to `SidecarRunner` using a two-tier discovery order:
  1. **Precompiled Binary (Preferred)**: Looks for `sidecars/go/sidecar` (or `sidecar.exe` on Windows) relative to the `tenets` executable directory.
  2. **Source Script Fallback**: If no precompiled binary is present, locates `sidecars/go/main.go` and executes `go run sidecars/go/main.go`.
- Files and `projectRoot` are streamed over `stdin` JSON; Go AST facts are parsed into the neutral `ParsedFacts` schema.

### 4. Failure Isolation, Timeout, and Crash Handling
- **Timeout Enforcement**: Each sidecar execution is subject to a configurable timeout (default: 30 seconds) enforced via a process wait monitor. If exceeded, the child process is terminated (`child.kill()`), a warning is printed to `stderr`, files are moved to `skipped_files`, and `is_partial: true` is set.
- **Process Crashes & Non-Zero Exits**: If the sidecar exits with non-zero or panics, `SidecarRunner` captures `child.stderr`, logs the error message, routes all files of that language to `skipped_files`, and sets `is_partial: true`.
- **Malformed JSON Protection**: If stdout contains invalid JSON, `serde_json::from_reader` error is caught, diagnostic logged, and files routed to `skipped_files`.
- **Individual Syntax Errors**: The Go sidecar catches per-file syntax errors internally and reports them in `skippedFiles: [...]`; Core merges them into `AnalysisResult.skipped_files`.
- **Exit Code Integrity**: Polyglot scans are isolated. Failures in one language adapter never abort scans of other languages or trigger tool exit code 2 (exit code 2 remains strictly reserved for CLI invocation/flag errors). Exit code evaluates to 0 or 1 based on findings from available facts.

## Consequences
- **Positive**: Zero disk I/O overhead: data streams directly between Rust and the sidecar process via memory pipes.
- **Positive**: Resilient polyglot execution: a hang or crash in an external toolchain never halts analysis of TypeScript or other languages.
- **Positive**: Native precompiled sidecar support allows near-instant execution when available, while `go run` fallback maintains zero-build source simplicity.
- **Negative**: Long-running or massive projects with thousands of Go files are subject to the 30-second timeout, requiring command-line tuning for exceptionally large repositories.
