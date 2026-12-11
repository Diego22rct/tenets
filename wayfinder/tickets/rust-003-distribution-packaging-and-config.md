---
id: rust-003
title: Design the Rust CLI distribution, npm platform packaging, and configuration engine
type: wayfinder:grilling
status: closed
assignee: diego
blocked_by: []
---

## Question

Decide how the compiled Rust CLI is distributed, packaged for npm, and configured:

1. **Hybrid npm + Standalone Distribution**:
   - Packaging architecture: tiny npm trampoline package `@diego22rct/tenets` delegating to platform packages (`@diego22rct/tenets-win32-x64`, `linux-x64`, `darwin-arm64`, etc.) matching the Biome/Oxlint model.
   - Preserving zero-config `npx @diego22rct/tenets <path>` behavior for Node developers.
   - Standalone releases: GitHub Releases binaries, Cargo (`cargo install tenets`), and direct installer scripts.
2. **Sidecar Source Packaging**:
   - How non-TypeScript sidecar source scripts (e.g. `sidecar.go`, `sidecar.py`) are packaged alongside the Rust binaries in the npm distribution.
3. **Configuration Engine in Rust**:
   - Parsing `tenets.config.json` and `tenets.config.toml` natively in Rust using `serde`.
   - Exporting and hosting the JSON Schema for IDE autocompletion and hover validation.
   - Handling legacy `tenets.config.ts`: how the Rust binary invokes `node` to evaluate TS config into JSON when `node` is present in `PATH`.
4. **CI Matrix & Release Pipeline**:
   - Automation for building cross-platform binaries (Linux x64/arm64, macOS x64/arm64, Windows x64/arm64) using GitHub Actions and publishing to npm and GitHub Releases.

Implementation is out of scope (map Destination) — this ticket ends at an architectural spec.

## Decision

Recorded in [ADR-0012: Rust CLI Distribution, Platform Packaging, and Configuration Engine](../../docs/adr/0012-rust-cli-distribution-packaging-and-config.md).

1. **Hybrid npm Platform Packages (Biome/Oxlint Architecture)**:
   - Root `@diego22rct/tenets` package publishes a ~20-line `bin/tenets.js` trampoline launcher with `optionalDependencies` pointing to 6 platform packages (`@diego22rct/tenets-win32-x64`, `linux-x64`, `darwin-arm64`, etc.).
   - Package managers download only the binary matching the host platform. Zero postinstall scripts ensures immunity against `--ignore-scripts` in CI.
   - Preserves zero-setup `npx @diego22rct/tenets <path>` workflow for Node developers.
   - Standalone binaries published to GitHub Releases and crates.io (`cargo install tenets`).
2. **Colocated Sidecars**:
   - Sidecar source scripts (`sidecars/go/main.go`, etc.) are packaged adjacent to the binary within each platform package and release tarball, resolved at runtime relative to `current_exe()`.
3. **Native Configuration Engine & JSON Schema**:
   - `ConfigLoader` natively parses `tenets.config.json` (or `.tenetsrc.json`) and `tenets.config.toml`.
   - Generates and hosts JSON Schema via `schemars` for instant IDE autocompletion and validation in VS Code via `"$schema"`.
   - Legacy `tenets.config.ts` delegates evaluation to `node` if present in `PATH`, or logs an actionable warning.
4. **Automated Cross-Compilation CI**:
   - GitHub Actions matrix workflow uses `cargo-zigbuild` and `cross` to cross-compile 6 native targets, packaging npm platform tarballs and standalone release archives simultaneously.
