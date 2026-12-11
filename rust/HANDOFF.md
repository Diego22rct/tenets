# Handoff — `tenets` Rust CLI and Polyglot Release

- **State**: The CLI is lifted to pure Rust. `cli-rs` calls `tenets-core::engine::analyze_path`, which routes through the in-process language registry. The first polyglot release enables TypeScript/JavaScript, Python, and Go. Java, C#, Dart, and Rust parser prototypes remain unregistered until they meet the support bar.
- **Verification**: Core tests pass (14); CLI tests and recorded behavior pass (2 unit tests and 262 trycmd cases); TypeScript compatibility tests pass (83); Clippy passes for both Rust manifests. The rebuilt Windows x64 release binary passes the 262-case app replay.
- **Release work**: The npm launcher and six platform packages are staged by `scripts/stage-rust-npm-release.mjs`. `publish.yml` has a bootstrap-only workflow-dispatch mode for creating the first six package names, OIDC publication through the sole `release.yml` caller, and installed-package smoke tests on all six platform runners. No packages or GitHub releases have been published.
- **First release process**: Land the prepared workflows on `master` with a `[skip ci]` commit, run the bootstrap workflow at package version `0.5.4`, publish the six platform packages interactively with npm 2FA, configure npm Trusted Publishing for `release.yml` on those six names, then push the approved release commit to `master` to produce `0.6.0`. The root package publisher has succeeded in previous release workflow runs.
- **External checks**: Hosted Linux/macOS/Windows x64 and ARM64 builds, OIDC for the new platform packages, and installed package smoke tests cannot be exercised from this local Windows checkout; the first polyglot workflow run is the remaining validation gate.
- **Key files**:
  - Product support and constraints: `README.md`
  - Release procedure: `docs/RELEASING.md`
  - Release workflow: `.github/workflows/release.yml`, `.github/workflows/publish.yml`
  - Package staging: `scripts/stage-rust-npm-release.mjs`
  - Design decisions: `rust/DECISIONS.md` and `docs/adr/0013-in-process-polyglot-npm-release.md`
  - Pure Rust app: `rust/app/Cargo.toml`, `rust/tenets-core/Cargo.toml`, `rust/cli-rs/Cargo.toml`
