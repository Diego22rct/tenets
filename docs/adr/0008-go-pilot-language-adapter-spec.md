# Go Pilot Language Adapter Specification

## Status
Accepted

## Context
With the language-neutral IR ([ADR-0001](0001-language-neutral-ir-wire-schema.md)), the `LanguageAdapter` seam ([ADR-0002](0002-language-adapter-seam-and-registry.md)), universal rule applicability ([ADR-0005](0005-universal-rule-catalog-and-presets.md)), and framework descriptors ([ADR-0006](0006-declarative-framework-descriptors.md)) accepted, the polyglot architecture required concrete validation. Ticket `lang-010` tasks us with choosing one non-TypeScript pilot language and specifying its adapter with sufficient precision to allow direct implementation handoff without unmade decisions.

The target languages evaluated were Python, Go, Java, and C#. The criterion for selection was which language **stresses the architecture most** while providing a clean, canonical toolchain.

## Decision

### 1. Pilot Language Selection: Go
We choose **Go** as the pilot language. Go stresses the architecture from a compiled, structural, non-class perspective:
- Structural types (`struct`, `interface`) rather than nominal classes, with methods attached via receivers.
- Implicit interface implementation without an `implements` keyword.
- Linguistic visibility via identifier capitalization (`IsExported`) and `internal/` package paths.
- No `new` keyword for object creation; dependency instantiation relies on struct literals.
- Pervasive `if err != nil` error handling that naturally stresses cyclomatic complexity thresholds.
- Canonical standard library parser (`go/parser`, `go/ast`, `go/token`) requiring zero third-party dependencies.

### 2. Sidecar Invocation and Process Model
- `GoLanguageAdapter` implements `LanguageAdapter` (`id: 'go'`).
- **Invocation**: One-shot batch execution per scan. `parseFiles(files, projectRoot)` spawns the Go sidecar once.
- **Transport**: Core feeds a JSON payload `{ "projectRoot": string, "files": string[] }` via `stdin` (avoiding OS `argv` length limits across platforms) and reads the Wire Envelope JSON `{ "version": 1, "language": "go", "files": [...], "skippedFiles": [...] }` from `stdout`.
- The sidecar parses all requested files concurrently in Go worker goroutines using `go/parser.ParseFile(fset, path, nil, parser.ParseComments)`.

### 3. File Discovery and Manifest Rules
- `extensions`: `['.go']`
- `manifestFiles`: `['go.mod', 'go.work']`
- `isSourceFile(filePath)`: Returns `true` if `filePath` ends with `.go`. `*_test.go` files are treated as source files unless excluded by standard user configuration (`ignore: ["**/*_test.go"]`). Core directory walking automatically excludes `vendor/` directories alongside `.git/`.
- Project Root: Found by walking upward until `go.mod`, `go.work`, or `.git` is reached.

### 4. Fact Extraction Mapping
The Go sidecar maps AST nodes to neutral facts as follows:

| Neutral Fact | Go AST Source | Extraction Logic |
| :--- | :--- | :--- |
| **`DeclarationFact`** | `ast.FuncDecl`, `ast.TypeSpec`, `ast.ValueSpec` | - `kind: 'function'` for top-level `ast.FuncDecl` without receiver.<br>- `kind: 'class'` for `ast.TypeSpec` with `ast.StructType`.<br>- `kind: 'interface'` for `ast.TypeSpec` with `ast.InterfaceType`.<br>- `kind: 'const'` for package `ast.ValueSpec`.<br>- **Visibility**: `internal` if path contains `/internal/` or `!ast.IsExported(ident.Name)`; `public` if `ast.IsExported(ident.Name)` and outside `internal/`. |
| **`ClassFact`** | `ast.TypeSpec` (`ast.StructType`) + attached methods | - `methodIds`: Aggregates all `ast.FuncDecl` whose receiver (`Recv`) matches the struct type name.<br>- `implementsInterfaces`: Populated via idiomatic Go compile-time assertions (`var _ Interface = (*Struct)(nil)`); heavy structural interface matching via `go/types` is omitted to maintain sub-millisecond per-file AST speeds. |
| **`CallFact`** | `ast.CompositeLit`, `ast.CallExpr` | - `isNewExpression: true` for struct literals `&StructName{...}` or `StructName{...}` where type is a user struct identifier/selector, and for `new(StructName)`.<br>- Primitives, `make(...)`, slices, and maps have `isNewExpression: false`. |
| **`FunctionFact`** | `ast.FuncDecl`, `ast.FuncLit` | - `loc`: Start and end line difference.<br>- `cyclomaticComplexity`: Standard McCabe (1 + `if`, `for`, `case` in `switch`/`select`, `&&`, `||`).<br>- `nestingDepth`: Maximum block depth (`ast.BlockStmt`).<br>- `statementCount`: Number of statements in `Body.List`.<br>- `normalizedBodySignature`: SHA-256 hash of token stream with comments stripped, whitespace normalized, and literals/identifiers replaced by generic tokens. |
| **`DependencyFact`** | `ast.ImportSpec` | - `specifier`: Import path.<br>- `isExternal`: `false` if `specifier` starts with the module name in `go.mod`; `true` if it is a standard library package (no dot in first segment) or external third-party repository. |
| **`referencedSymbols`** | `ast.Ident`, `ast.SelectorExpr` | - Collects all referenced identifier names in the file to feed the Core symbol index. |

### 5. Framework Descriptors & Role Tagging
Go does not have class/method decorators. Framework roles are detected via declarative descriptors in Core and signature inspection in the sidecar:
- **Framework Descriptors**:
  - `gin`: `manifestDependencies: ['github.com/gin-gonic/gin']`, `importPrefixes: ['github.com/gin-gonic/gin']`.
  - `echo`: `manifestDependencies: ['github.com/labstack/echo/v4', 'github.com/labstack/echo']`, `importPrefixes: ['github.com/labstack/echo']`.
  - `net-http`: `manifestDependencies: []`, `importPrefixes: ['net/http']`.
- **Role Detection**:
  - `route-handler`: Functions/methods matching signatures `func(c *gin.Context)`, `func(c echo.Context) error`, or `func(w http.ResponseWriter, r *http.Request)`.
  - `entry-point`: `func main()` in `package main`.
  - Framework-tagged functions suppress false positives in `yagni/unused-export`.

### 6. Configuration & Threshold Presets
In `DEFAULT_LANGUAGE_PRESETS['go']`:
- `kiss/cyclomatic-complexity`: Threshold set to 15 (vs 10) to accommodate idiomatic Go error checking (`if err != nil`).
- All other universal rules (`srp/function-length`, `srp/class-method-count`, `dry/exact-duplicate`, `kiss/nesting-depth`, `dip/direct-instantiation`, `yagni/unused-export`, `yagni/single-impl-interface`) run with default thresholds.

### 7. Toolchain Requirements & Failure Isolation
- **Prerequisite**: Go 1.18+ (required for generic syntax parsing in `go/parser`).
- **Missing Toolchain**: If `go` is missing from `PATH` (`ENOENT`), Core catches the error, marks `isPartial: true`, adds all `.go` files to `skippedFiles`, logs a diagnostic to stderr, and continues analysis for other languages without throwing or setting exit code 2.
- **Parse Errors**: The Go sidecar isolates syntax errors per file; unparseable files are returned in `skippedFiles` while valid files in the module are fully analyzed.

## Consequences
- **Positive**: Proves that the language-neutral IR and universal rule catalog cleanly accommodate structural, non-class languages.
- **Positive**: The Go AST implementation requires zero external runtime dependencies, using only the Go standard library.
- **Positive**: Complete handoff specification: sidecar inputs/outputs, fact mapping, framework detection, and failure modes are fully defined.
- **Negative**: Compile-time interface satisfaction is limited to explicit assertions; implicit structural satisfaction without explicit assertions is not checked to avoid `go/types` performance penalties.
