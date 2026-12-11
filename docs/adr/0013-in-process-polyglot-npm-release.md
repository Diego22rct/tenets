# In-Process Polyglot CLI and npm Release Pipeline

## Status
Accepted (2026-12-10)

## Context

The pure Rust CLI already routes files through the `tenets-core` adapter registry. Runtime sidecars would require users to install language toolchains and would make npm usage less predictable. The existing adapters for Java, C#, Dart, and Rust are prototypes with insufficient confidence for a stable support promise. The Go extractor is handwritten and needs a grammar-backed syntax check.

## Decision

- Parse in-process using Rust dependencies; no language compiler is required at runtime.
- Enable TypeScript/TSX, JavaScript/JSX/MJS/CJS, Python, and Go. Keep Java, C#, Dart, and Rust unregistered until their parsers meet the support bar.
- Validate Go syntax with the official Tree-sitter Go grammar before extracting facts.
- Keep the existing TypeScript programmatic API export. The CLI executable is a JavaScript trampoline that launches a platform binary.
- Build packages for `linux-x64`, `linux-arm64`, `darwin-x64`, `darwin-arm64`, `win32-x64`, and `win32-arm64`. Publish platform packages before the root package; publish standalone archives to GitHub Releases.
- Generate the release package manifest from the tag version in CI. Do not publish from this working session; the tag pipeline must pass first.

## Consequences

CLI users need Node only to run the npm trampoline and do not need language-specific toolchains. Build and release CI must compile and test all six native targets. Feature releases must preserve the source package's JavaScript API while documenting that its polyglot behavior is CLI-only.

The earlier sidecar design in ADR-0011 and the sidecar distribution parts of ADR-0012 remain historical alternatives; they do not describe the first Rust release.
