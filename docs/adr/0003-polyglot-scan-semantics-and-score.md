# Polyglot Scan Semantics and Quality Score

## Status
Accepted

## Context
When analyzing a monorepo containing multiple languages (e.g. TypeScript, Go, and Python), `tenets` must decide how scans are executed, how the `findings/KLOC` quality score is calculated across languages with different natural code densities, how output is grouped, and how partial toolchain availability affects exit codes.

## Decision
1. **Execution Model**:
   - `tenets .` performs a **unified scan** by default, automatically analyzing all supported languages present in the project.
   - An optional `--lang <name>` CLI flag is supported to restrict the scan to a specific language without altering the single-command CLI architecture.
2. **Quality Score**:
   - The top-level `score` remains a **global blended density metric** (severity-weighted findings per total KLOC across all scanned files), maintaining full backward compatibility with existing terminal gauges and JSON parsers.
   - An optional `languageScores?: Record<string, number>` breakdown is added to `AnalysisResult` for consumers that need per-language granularity.
3. **Output Grouping**:
   - Findings remain grouped by file (`files[filePath]`) at the root of the report, preserving the stable public contract established in Ticket 010. File paths already supply project and language context; findings optionally include a `language?: string` property.
4. **Partial Toolchain Availability & Exit Codes**:
   - If an adapter fails or an ecosystem toolchain is missing, the unanalyzed files are added to `skippedFiles`, `isPartial: true` is set on `AnalysisResult`, and a warning diagnostic is logged to stderr.
   - The exit code contract from Ticket 005 (`0` = clean, `1` = violations $\ge$ threshold, `2` = tool error) is strictly preserved. Missing toolchains for optional languages do not cause an exit code `2`.
5. **Contract Compatibility**:
   - All additions to `AnalysisResult` (`languages`, `languageScores`, `isPartial`) and `Finding` (`language`) are optional and additive. Existing AI agent guidance (`tenets install`) and CI workflows continue to function without modification.

## Consequences
- **Positive**: Running `tenets` on a polyglot repo produces an actionable, consolidated report in a single command run without requiring user orchestration.
- **Positive**: Terminal and JSON format contracts remain completely stable for existing tools and agent integrations.
- **Negative**: A single global density score blends languages with different verbosity characteristics (e.g. Go vs Python), though the optional `languageScores` breakdown mitigates this for deeper analysis.
