---
id: lang-012
title: Decide how the language sidecars are distributed, built and versioned
type: wayfinder:grilling
status: closed
assignee: diego
blocked_by: []
---

## Question

[Decide the parsing technology for non-TypeScript languages](lang-003-parsing-technology-decision.md) settled that each language is parsed by a **sidecar program written in that language**, walking its native AST and emitting `tenets`'s neutral facts. That means `@diego22rct/tenets` — an npm package — now has to deliver a Python program, a Go program, a Java program and a C# program to the user's machine.

Ticket 007 settled distribution as "published to npm, run via `npx @diego22rct/tenets <path>`". That answer doesn't cover this.

Decide:

- **Ship source, or ship built artifacts?** The toolchain is required to be present anyway (map Notes), so source is viable: `python sidecar.py`, `go run`, `java Sidecar.java` (single-file source launch, JDK 11+), `dotnet run`. That means zero build infrastructure and no cross-compilation matrix — but it pays compile/startup cost on **every run** for Go, Java and C#, and `go run` in particular writes to a build cache that may not exist in a locked-down CI. Prebuilt binaries invert every one of those trade-offs and reintroduce a platform matrix.
- **Do the sidecars live in the npm package, or are they fetched?** In-package keeps install atomic and versioning trivial, at the cost of shipping four language runtimes' worth of source to every user — including the ~90% who only analyze TypeScript. Fetch-on-first-use keeps the base install small but adds a network dependency, a cache location, and an offline-CI failure mode.
- **How is a sidecar versioned against the fact schema it emits?** This is the sharp one. The schema is now a **cross-language wire contract** implemented four times independently. If a sidecar is cached or fetched separately from the CLI, the two can drift. Decide whether the schema carries an explicit version the CLI checks, whether sidecars are pinned to the exact CLI version, or whether in-package shipping makes the question disappear by construction.
- **What is the minimum toolchain version per language**, and what happens on a mismatch? Single-file `java` source launch needs JDK 11+; the research found jdtls needs JDK 21 (not relevant if we don't use jdtls, but indicative of how far apart "installed JDK" and "JDK we need" can be). This resolves into the same skip-and-declare-partial posture the parsing decision set, but the *detection* — how the CLI learns a toolchain is too old before spending a run on it — needs a shape.
- **Does the repo become a polyglot repo?** Four sidecars in four languages means `tenets`'s own CI must have four toolchains to test them, and `vitest` can no longer be the whole test story. Say so explicitly if yes — it is a real cost of the parsing decision, not a surprise to discover later.

Constraint: whatever is decided must keep `npx @diego22rct/tenets <path>` working for a pure-TypeScript project with no extra setup. That is the existing, working behavior and the majority case.

## Decision

Recorded in [ADR-0009: Sidecar Distribution, Toolchain Lifecycle, and Polyglot Governance](../../docs/adr/0009-sidecar-distribution-and-repo-governance.md).

1. **In-Package Source Script Distribution**: Sidecars are distributed as source scripts directly bundled inside the npm package (`dist/sidecars/<language>/...`). This adds <200 KB total to the package, avoids cross-compilation matrices across OS/architectures, and executes via native toolchains (`python`, `go run`, `java Sidecar.java` single-file launch, `dotnet run`).
2. **Atomic Versioning by Construction**: In-package distribution guarantees sidecars and the CLI are strictly pinned to the same release, eliminating cache drift and version skew. Forward compatibility is guarded by the `{ "version": 1 }` envelope check.
3. **Minimum Toolchains & Lazy Pre-Flight Probes**: Toolchain versions are validated once via lazy cached probes (`<binary> --version`): Go 1.18+, Python 3.9+, JDK 11+, .NET 8.0+. Missing or outdated toolchains skip gracefully into `skippedFiles` with `isPartial: true` and actionable stderr diagnostics without throwing exit code 2.
4. **Polyglot Testing & CI Matrix**: Core rule tests in `vitest` remain 100% in-memory against normalized facts. Adapter integration tests conditionally skip locally if a toolchain is absent (`describe.skipIf(!hasToolchain)`), while GitHub Actions CI uses dedicated setup steps (`actions/setup-go`, `actions/setup-python`, `actions/setup-java`, `actions/setup-dotnet`) in matrix jobs to guarantee 100% test coverage.
5. **Agent Guidance (`tenets install`)**: Remains universal and language-agnostic across all repositories.
