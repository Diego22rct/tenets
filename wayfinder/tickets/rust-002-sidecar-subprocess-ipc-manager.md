---
id: rust-002
title: Design the Rust sidecar subprocess manager, JSON IPC transport, and failure isolation
type: wayfinder:grilling
status: closed
assignee: diego
blocked_by: []
---

## Question

Decide how the Rust core manages, invokes, and isolates language sidecars:

1. **Subprocess Invocation & Transport**:
   - How the Rust engine spawns sidecar processes (`std::process::Command` with piped stdin/stdout).
   - How file lists are streamed over stdin JSON and Wire Envelope responses are deserialized with `serde_json`.
2. **Toolchain Probing & Verification**:
   - How lazy pre-flight toolchain probing (`<binary> --version`) is implemented and cached in Rust.
   - Handling of missing toolchains (`ENOENT`) or outdated versions (Go < 1.18, Python < 3.9, JDK < 11, .NET < 8) setting `is_partial: true` and reporting to `skipped_files`.
3. **Go Pilot Integration**:
   - Concretely how the Go pilot sidecar (ADR-0008) is invoked from Rust (`go run ...` or built executable), passing `{ "projectRoot": string, "files": string[] }` and deserializing Go facts into `ParsedFacts`.
4. **Resilience & Timeout Handling**:
   - How timeouts, malformed JSON, and unexpected sidecar crashes are intercepted to ensure polyglot scans complete gracefully.

Implementation is out of scope (map Destination) — this ticket ends at an architectural spec.

## Decision

Recorded in [ADR-0011: Rust Sidecar Subprocess Manager, JSON IPC Transport, and Failure Isolation](../../docs/adr/0011-rust-sidecar-subprocess-ipc-manager.md).

1. **Piped Stdio Streaming via `SidecarRunner`**:
   - Generic subprocess runner using `std::process::Command` with piped `stdin`/`stdout`/`stderr`.
   - Serializes `{ projectRoot, files }` directly to `child.stdin`; streams Wire Envelope JSON directly from `child.stdout` via `serde_json::from_reader` (zero temporary disk files and zero buffer duplication).
2. **Lazy Toolchain Probing with In-Memory Cache**:
   - Toolchains probed on first file encounter via `<binary> --version` and cached in thread-safe memory.
   - Validates minimum versions: Go 1.18+, Python 3.9+, JDK 11+, .NET 8.0+.
   - Missing or outdated binaries log clear warnings to `stderr`, move files to `skipped_files`, and set `is_partial: true` without crashing other languages.
3. **Go Pilot Execution**:
   - Two-tier discovery: seeks precompiled `sidecars/go/sidecar` executable first for instant launch; falls back to `go run sidecars/go/main.go` when source is present.
4. **Timeout & Crash Resilience**:
   - Configurable timeout (default 30s) kills hung subprocesses cleanly.
   - Subprocess crashes, non-zero exits, or malformed JSON log stderr diagnostics, route files to `skipped_files`, and set `is_partial: true`.
   - Non-failing language adapters (e.g. in-process TypeScript via oxc) complete normally; exit code evaluates to 0 or 1 based on findings without triggering exit code 2.
