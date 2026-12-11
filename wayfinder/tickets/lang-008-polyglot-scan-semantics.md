---
id: lang-008
title: Decide polyglot scan semantics and what findings/KLOC means across languages
type: wayfinder:grilling
status: closed
assignee: diego
blocked_by: [lang-006]
---

## Question

Point `tenets` at a monorepo holding TypeScript, Python and Go. What happens?

- **One pass or one language per run?** `tenets .` detecting every language present and emitting a single `AnalysisResult`, or `tenets . --lang python` with the user orchestrating. The first is the better product and forces the score question below; the second is honest and cheap. Ticket 005 settled on a single command with no subcommands — decide whether a `--lang` flag fits that shape or fights it.
- **What does the score mean now?** Ticket 011 defined it as severity-weighted findings per KLOC, global-only, informational. Across languages that number silently averages ecosystems with different natural densities — a Java codebase and a Python one are not comparable at 50 LOC per function. Options: one blended score (and admit it's rough), per-language scores, or no score in polyglot mode. Ticket 011 deliberately rejected per-file breakdown for v1; per-*language* is a different question.
- **`AnalysisResult` shape.** It carries `framework` and `frameworks` at top level, with no language dimension. Does it gain `language`/`languages`, do findings carry their language, or does polyglot output become a map keyed by language? This is a documented stable-contract change — say what breaks for `--format json` consumers and for `tenets install`.
- **Output grouping.** Ticket 010 settled on a summary header plus findings grouped by file. Does language become a grouping level above file, or does the file path already carry enough signal?
- **Partial availability.** If Go's toolchain is present and Python's isn't (lang-003), a polyglot run is partially blind. Does that surface as `skippedFiles`, as a distinct warning, or as a non-zero exit? Exit codes are a settled contract from Ticket 005 (`0`/`1`/`2`) — do not casually add a fourth.

## Resolution (2026-09-14)

**`tenets` performs unified polyglot scans in a single pass by default with an optional `--lang` filter; the score stays a global blended density metric with an optional per-language breakdown, and exit codes 0/1/2 remain strictly preserved.**

Decided:

- **Execution Model:** `tenets .` detects and scans all supported languages present in one unified pass. An optional `--lang <name>` CLI filter flag is provided to restrict analysis to a specific language without altering the single-command CLI architecture.
- **Quality Score:** Top-level `score` remains a global blended density metric (`severity-weighted findings / total KLOC`) across all analyzed languages, preserving terminal gauge rendering and backward compatibility. `AnalysisResult` gains an optional `languageScores?: Record<string, number>` property for detailed per-language scoring.
- **Output Grouping:** File-based grouping (`files[filePath]`) remains the root structure for findings in both JSON and terminal output (preserving the Ticket 010 contract). Findings optionally include `language?: string`.
- **Partial Toolchain Availability & Exit Codes:** Missing language toolchains or adapter errors add unanalyzed files to `skippedFiles`, flag `isPartial: true` in `AnalysisResult`, and log a warning to stderr. The exit code contract from Ticket 005 (`0`/`1`/`2`) is strictly preserved; partial runs do not exit with code 2.
- **Public Contract Additions:** `AnalysisResult` gains optional additive fields (`languages?: string[]`, `languageScores?: Record<string, number>`, `isPartial?: boolean`), maintaining 100% backward compatibility for existing `--format json` parsers and `tenets install` AI agent integrations.
- **ADR Recorded:** Detailed architectural trade-offs documented in [`docs/adr/0003-polyglot-scan-semantics-and-score.md`](../../docs/adr/0003-polyglot-scan-semantics-and-score.md).
