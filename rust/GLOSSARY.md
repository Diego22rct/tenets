# Domain Glossary — `tenets` Rust Port

Maps domain terms from `CONTEXT.md` and `src/core/types.ts` to consistent Rust identifiers across all crates.

| Domain Term | Meaning | Original TS | Rust Name |
| --- | --- | --- | --- |
| Framework | Supported web/app framework detected from `package.json` or imports | `Framework` (`'angular' \| 'nestjs' \| 'hono' \| 'nextjs'`) | `enum Framework` (`Angular`, `NestJs`, `Hono`, `NextJs`) |
| Framework Role | Semantic role assigned to a fact by framework-detection heuristics | `FrameworkRole` | `struct FrameworkRole` + `enum RoleKind` |
| Location | 1-based line/column source span in a file | `Location` | `struct Location` (`file`, `start_line`, `start_column`, `end_line`, `end_column`) |
| Fact (Function) | Normalized semantic metrics for a function/method/arrow | `FunctionFact` | `struct FunctionFact` |
| Fact (Class) | Normalized semantic metrics for a class declaration | `ClassFact` | `struct ClassFact` |
| Fact (Call) | Call or `new` instantiation site | `CallFact` | `struct CallFact` |
| Fact (Export) | Exported declaration (`function`, `class`, `const`, `type`, `default`) | `ExportFact` | `struct ExportFact` + `enum ExportKind` |
| Fact (Import) | Static `import` statement | `ImportFact` | `struct ImportFact` |
| Fact (Dynamic Import) | Dynamic `import(...)` expression | `DynamicImportFact` | `struct DynamicImportFact` |
| Body Signature | Normalized cryptographic hash (SHA-256) of a function body with identifiers/literals masked | `normalizedBodySignature` | `normalized_body_signature: String` |
| Parsed Facts | Collection of all facts, skipped files, and LOC counts for a scan | `ParsedFacts` | `struct ParsedFacts` |
| Adapter | Component that walks files and extracts normalized facts from TypeScript ASTs | `typescript-adapter.ts` | `mod adapter` (`parse_facts`, `parse_files`, `find_source_files`, `find_project_root`) |
| Principle | Software design discipline (`SOLID`, `DRY`, `KISS`, `YAGNI`) | `Finding['principle']` | `enum Principle` (`Solid`, `Dry`, `Kiss`, `Yagni`) |
| Severity | Finding severity (`info`, `warning`, `error`) | `Finding['severity']` / `Severity` | `enum Severity` (`Info`, `Warning`, `Error`) |
| Confidence | Heuristic confidence (`high`, `medium`, `low`) | `Finding['confidence']` | `enum Confidence` (`High`, `Medium`, `Low`) |
| Rule | Inspection routine checking normalized facts against a principle | `src/core/rules/*.ts` | `mod rules` |
| Finding | Specific violation produced by a rule at a source location | `Finding` | `struct Finding` |
| Analysis Result | Aggregate findings, skipped files, severity-weighted score, and detected frameworks | `AnalysisResult` | `struct AnalysisResult` |
| CLI Options | Parsed CLI flags (`path`, `format`, `failOn`, `help`) | `CliOptions` | `struct CliOptions` |
| CLI Result | Exit code (`0`/`1`/`2`) and stdout string | `CliResult` | `struct CliResult` |
