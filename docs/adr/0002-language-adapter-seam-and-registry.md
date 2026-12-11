# LanguageAdapter Seam and Static Registry

## Status
Accepted

## Context
In the original architecture, `src/core/analyze.ts` imported `parseFiles`, `findSourceFiles`, `isSourceFileName`, and `findProjectRoot` directly from `typescript-adapter.ts`. There was no language abstraction, and adding Python, Go, Java, and C# would have required either contorting `analyze.ts` with multiple ad-hoc imports or duplicating directory walking and `.gitignore` handling across all adapters.

## Decision
We establish a formal `LanguageAdapter` seam and a static core registry:
1. **Division of Responsibility**:
   - **Core** owns directory walking, `.gitignore` filtering, default directory exclusions, and project root discovery (walking upward for `.git` or any registered adapter's manifest file).
   - **LanguageAdapter** exposes its claimed file extensions, manifest filenames, a source file predicate, fact parsing, and an optional framework-detection hook:
     ```ts
     export type Language = 'typescript' | 'python' | 'go' | 'java' | 'csharp';

     export interface LanguageAdapter {
       readonly id: Language;
       readonly extensions: readonly string[];
       readonly manifestFiles: readonly string[];
       isSourceFile(filePath: string): boolean;
       parseFiles(files: string[], projectRoot: string): Promise<ParsedFacts>;
       detectFrameworks?(projectRoot: string, facts: ParsedFacts): { primary?: string; frameworks: string[] };
     }
     ```
2. **Registration & Discovery**: Core maintains a static built-in registry (`Map<Language, LanguageAdapter>`) for the 5 target languages (`typescript`, `python`, `go`, `java`, `csharp`). Third-party dynamic plugin loading is explicitly deferred.
3. **File Routing**: Files discovered during directory walks are grouped by adapter using their extension and the adapter's `isSourceFile` predicate (e.g. TS excluding `.d.ts`). Unmapped files in a directory walk are ignored; targeting a single unsupported file throws a CLI error.
4. **Failure Isolation**: Core isolates adapter executions in a `try/catch`. If an adapter fails (e.g. sidecar crash, missing toolchain), its files are placed in `skippedFiles`, `isPartial: true` is set on `AnalysisResult`, a diagnostic is emitted to stderr, and analysis continues for the remaining languages.

## Consequences
- **Positive**: The TypeScript adapter fits this interface naturally without contortion; its parsing logic remains unchanged.
- **Positive**: Common filesystem traversal, `.gitignore` filtering, and ignored directory management are centralized once in core.
- **Positive**: Polyglot scans are resilient: a failure in one language toolchain does not terminate the scan of other languages.
- **Negative**: Third-party adapter plugins cannot be registered without modifying core, which is an accepted trade-off for simplicity in v1.
