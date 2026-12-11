# Architectural Decisions — `tenets` Whole-App Rust Port

## ADR-001: Standalone pure Rust CLI binary
Status: accepted (2026-11-25)
Context: `@diego22rct/tenets` is a TypeScript static analysis CLI (`dist/cli/index.js`) with two commands: default codebase analysis (`tenets [path] [--format] [--fail-on] [--help]`) and `tenets install [path]`. It also exports a JS programmatic API (`dist/core/index.js`).
Decision: Port `tenets` into a standalone pure Rust CLI binary (`rust/app`) covering both analysis and `install`. Organize the core engine as a reusable Rust library crate, and do not maintain JS/napi-rs bindings after lift.
Consequences: The final lifted artifact is a single self-contained native binary with zero Node.js runtime dependency. The original TypeScript package remains untouched in place as reference and for any JS programmatic consumers until the user decides to retire it.

## ADR-002: Rust crate replacements (`oxc_parser`, `ignore`, `owo-colors`)
Status: accepted (2026-11-25)
Context: The original app depends on three npm packages: `typescript` (7.0.2 `unstable/ast`), `ignore`, and `picocolors`. Inspection of `src/core/adapter/typescript-adapter.ts` confirmed it only traverses ASTs (`getSourceFile`) and never invokes TypeScript's type checker.
Decision: Replace `typescript` with `oxc_parser` (`oxc`), `ignore` with the Rust `ignore` crate, and `picocolors` with `owo-colors` (matching `isTTY` and `NO_COLOR` behavior).
Consequences: Eliminates the TypeScript 7 native compiler IPC concurrency stall while covering 100% of required AST extraction. AST edge cases (TSX, decorators, 1-based line/column math, token normalization for duplicate body signatures, and regexes in framework detection) must be verified against recorded cases.

## ADR-003: Two-wave port matching tangled module groups
Status: accepted (2026-11-25)
Context: `rust-anything analyze . --whole-app` identified two mutually-importing module clusters:
- Wave 0: `src/core/`, `src/core/adapter/`, `src/core/rules/` (1,425 LOC)
- Wave 1: `src/cli/`, `src/cli/commands/`, `src/cli/formatters/` (329 LOC)
Decision: Port Wave 0 as one cohesive unit and Wave 1 as one cohesive unit, rather than splitting mutually-dependent directories with temporary cross-boundary glue.
Consequences: Zero throwaway inter-module glue; Wave 0 is fully self-contained and gated before Wave 1 wires the CLI commands and formatters.

## ADR-004: Byte-for-byte CLI equivalence bar
Status: accepted (2026-11-25)
Context: External consumers and AI agents rely on `tenets` stdout (`terminal` and `--format json`), exit codes (`0`, `1`, `2`), JSON key ordering, score rounding/formatting, and `install` output.
Decision: Require byte-for-byte identical stdout, stderr, exit codes, JSON key order, and files written by `install` (including keeping `AGENT_RULE` text unchanged) across all recorded CLI cases. Any intentional wording or UX change is deferred until after lift.
Consequences: Use `indexmap` / `serde_json` (`preserve_order`) wherever JS object insertion order reaches output, match JS `Math.round` / score formatting semantics, and verify every case via `rust-anything app replay`.

## ADR-005: Target platforms and Rust toolchain
Status: accepted (2026-11-25)
Context: Development and verification run on Windows (`x86_64-pc-windows-msvc`, Cargo `1.100.0`), while users may run `tenets` on Windows, Linux, or macOS.
Decision: Target stable Rust using portable pure-Rust crates verified locally on Windows, avoiding platform-specific hacks so Linux and macOS builds work cleanly. No special binary-size or MSRV constraint beyond current stable Rust.
Consequences: Standard cross-platform crates (`clap`, `oxc_parser`, `ignore`, `owo-colors`, `serde`, `serde_json`, `indexmap`) are permitted without C-toolchain lock-in.

## ADR-006: Wave checkpoints and reference cutover
Status: accepted (2026-11-25)
Context: A whole-app port benefits from explicit human verification at major milestones before removing the fallback.
Decision: Pause for user approval after each wave (after Wave 0 is gated and wired, and after Wave 1 is wired before `app lift`). Keep the original TypeScript implementation untouched in place as reference until the user approves cutover.
Consequences: Safe incremental cutover with working kill switches (`RUST_ANYTHING_UNIT_<NAME>=original`) until lift.

## ADR-007: Replace uncaught Node.js stack traces on `install` ENOENT with clean Rust ENOENT stderr
Status: accepted (2026-11-26)
Context: On 18 `trap-*-install` cases (`tenets install <nonexistent-dir>`), the original TypeScript CLI crashes with an uncaught `fs.writeFileSync` exception and prints a 20-line Node.js v26.12.1 stack trace to stderr with exit code `1`. The pure Rust binary exits with the same exit code `1` and prints `Error: ENOENT: no such file or directory, open '<path>'` to stderr.
Decision: Update the 18 `rust/app-cases/trap-*-install.stderr` files to expect the clean single-line `Error: ENOENT: no such file or directory, open '[CWD]\<arg>\AGENTS.md'` message rather than mimicking a Node.js internal stack trace.
Consequences: Preserves identical exit code (`1`), empty stdout, and ENOENT error semantics while allowing `app replay` (262/262) and `app lift` to pass cleanly on the pure Rust binary.

## ADR-008: In-process Rust parsers for the first polyglot release
Status: accepted (2026-12-10)
Context: The pure Rust CLI already routes source files through `tenets-core` language adapters. Packaging language sidecars would require users to install and maintain the corresponding Go, Python, Java, or .NET toolchains, weakening the zero-setup npm experience. The existing Java, C#, Dart, and Rust parser prototypes do not yet have enough coverage to advertise as supported.
Decision: Keep parsing in-process with Rust crates. The first polyglot release supports TypeScript/TSX, JavaScript/JSX/MJS/CJS, Python, and Go. Keep Java, C#, Dart, and Rust outside the public adapter registry until their parsers and characterization coverage meet the release bar. Preserve the shared `ParsedFacts` contract and universal Rust rules. Publish through a small npm launcher plus optional platform-specific binary packages, with standalone release binaries as a secondary distribution.
Consequences: Users do not need language toolchains to run the analyzer. Language support is gated by parser quality and recorded behavior, not merely file extensions. This supersedes the sidecar distribution decisions in the polyglot design tickets for the initial Rust release; sidecars remain a fallback if an in-process parser cannot meet the required fidelity.
