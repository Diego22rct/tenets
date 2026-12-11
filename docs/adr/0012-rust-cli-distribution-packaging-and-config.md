# Rust CLI Distribution, Platform Packaging, and Configuration Engine

## Status
Superseded for the first Rust release by [ADR-0013](0013-in-process-polyglot-npm-release.md). The configuration engine and schema decision remains open and is not part of this release.

## Context
With the Rust core architecture ([ADR-0010](0010-rust-core-engine-and-oxc-ts-parser.md)) and the subprocess sidecar manager ([ADR-0011](0011-rust-sidecar-subprocess-ipc-manager.md)) established, we must finalize how `@diego22rct/tenets` is distributed, packaged, and configured as a compiled Rust binary.

A critical invariant established in early tickets is that `npx @diego22rct/tenets <path>` must continue to work seamlessly for Node/TypeScript developers without requiring manual Rust toolchain installation. Simultaneously, polyglot repositories in Go, Python, Java, or C# must be able to use `tenets` as a standalone binary with declarative configuration that does not depend on a Node environment.

## Decision

### 1. Hybrid npm Platform Packages (Biome/Oxlint Model)
We adopt the proven multi-package optional dependencies architecture:
- **Root Package (`@diego22rct/tenets`)**:
  - Published to npm as a lightweight package containing:
    - `bin/tenets.js`: A ~20-line JavaScript trampoline launcher.
    - Declarative `optionalDependencies` pointing to platform-specific binary packages:
      - `@diego22rct/tenets-win32-x64`
      - `@diego22rct/tenets-win32-arm64`
      - `@diego22rct/tenets-linux-x64`
      - `@diego22rct/tenets-linux-arm64`
      - `@diego22rct/tenets-darwin-x64`
      - `@diego22rct/tenets-darwin-arm64`
  - The package manager (npm, pnpm, yarn) automatically downloads only the platform package matching the host OS and architecture.
  - `bin/tenets.js` detects the platform binary path and executes it synchronously via `child_process.spawnSync(binaryPath, process.argv.slice(2), { stdio: 'inherit' })`, forwarding the exit code.
  - No `postinstall` script is used, guaranteeing resilience in locked-down CI environments using `--ignore-scripts`.
- **Standalone Releases**:
  - Precompiled platform tarballs are published directly to GitHub Releases for standalone environments.
  - The crate is published to crates.io for Rust users (`cargo install tenets`).

### 2. Colocated Sidecar Packaging
- The `sidecars/` source folder (`sidecars/go/main.go`, and future sidecars) is packaged directly adjacent to the compiled `tenets` binary within each platform package and standalone release tarball.
- At runtime, `SidecarRunner` discovers sidecars relative to the executable path via `std::env::current_exe()?.parent().unwrap().join("sidecars")`.
- Guarantees deterministic sidecar location across both `npx` invocations and standalone binary installs without relying on global filesystem paths.

### 3. Native Configuration Engine & JSON Schema Autocompletion
- **Discovery Precedence in Rust `ConfigLoader`**:
  1. `tenets.config.json` (or `.tenetsrc.json`) -> parsed natively via `serde_json`.
  2. `tenets.config.toml` (or `tenets.toml`) -> parsed natively via `toml`.
  3. Legacy `tenets.config.ts`:
     - If detected, `tenets` checks for `node` in `PATH`.
     - If `node` is available: spawns `node` to evaluate the file and emit JSON, which Rust parses via `serde_json`.
     - If `node` is absent: logs an informative warning to `stderr` advising that TypeScript configuration requires Node, and falls back to built-in presets.
  4. Zero-config default: Built-in presets (`DEFAULT_LANGUAGE_PRESETS`) if no config file is present.
- **JSON Schema Validation**:
  - The `schemars` crate auto-generates `schema.json` from the Rust `TenetsConfig` struct.
  - Schema is published to GitHub Pages / unpkg, allowing users to add `"$schema": "https://raw.githubusercontent.com/Diego22rct/tenets/main/schema.json"` for instant IDE autocompletion, hover docs, and type validation in VS Code, JetBrains, and Neovim without needing TypeScript.

### 4. Cross-Compilation CI Release Pipeline
- An automated GitHub Actions matrix workflow builds on `ubuntu-latest`, `macos-latest`, and `windows-latest`.
- Uses `cargo-zigbuild` and `cross` to produce release binaries across 6 targets:
  - Linux x86_64 (glibc & musl) / aarch64
  - macOS x86_64 / aarch64 (Apple Silicon)
  - Windows x86_64 / aarch64
- Generates platform npm tarballs and standalone release archives in a single unified release workflow.

## Consequences
- **Positive**: Preserves zero-setup `npx @diego22rct/tenets <path>` execution for Node developers while delivering native compiled Rust speed.
- **Positive**: Polyglot Go/Python/Java repositories can run `tenets` with zero Node or npm dependencies via standalone binaries or Cargo.
- **Positive**: Native JSON/TOML configuration with JSON Schema provides instant IDE autocompletion across all codebases without TypeScript compiler overhead.
- **Positive**: Avoids fragile postinstall scripts that fail under corporate security policies.
- **Negative**: Publishing requires maintaining 7 npm packages (1 root + 6 platform packages) coordinated through GitHub Actions.
