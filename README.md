# @diego22rct/tenets

Polyglot static analysis CLI for SOLID, DRY, KISS, and YAGNI design issues. The CLI is a native Rust binary distributed through npm platform packages, so running it does not require a Rust toolchain or the analyzed language's compiler.

The first Rust CLI release supports **TypeScript, TSX, JavaScript, JSX, MJS, CJS, Python, and Go**. Java, C#, Dart, and Rust source files are not analyzed yet. Framework-specific recognition currently applies to TypeScript and JavaScript projects using Hono, Next.js, Angular, or NestJS; Python and Go use the generic rules.

## CLI usage

```sh
npx @diego22rct/tenets [path] [options]
```

`path` defaults to the current directory. The npm package selects a prebuilt binary for Windows, Linux, or macOS on x64 or ARM64. Linux binaries target glibc 2.39 or newer; macOS binaries target macOS 11 or newer.

| Flag           | Values                         | Default    | Meaning                                           |
| -------------- | ------------------------------ | ---------- | ------------------------------------------------- |
| `--format`     | `terminal` \| `json`           | `terminal` | Output format                                     |
| `--fail-on`    | `info` \| `warning` \| `error` | `warning`  | Minimum severity that causes a non-zero exit code |
| `--help`, `-h` | —                              | —          | Print usage and exit                              |

Exit codes: `0` means no findings met the threshold, `1` means findings met it, and `2` means the tool could not analyze the requested path.

```sh
npx @diego22rct/tenets ./src --format json --fail-on error
```

JSON output has the shape `{ summary, framework, frameworks, files, skippedFiles }`. Findings are grouped by file. The score is severity-weighted findings per 1,000 analyzed lines (`info`=1, `warning`=3, `error`=5).

## Rules

| Rule                          | Principle | Signal                                                                 | Default |
| ----------------------------- | --------- | ---------------------------------------------------------------------- | ------- |
| `srp/function-length`         | SOLID     | Function body exceeds 50 lines                                         | warning |
| `srp/class-method-count`      | SOLID     | Class has more than 10 methods                                         | warning |
| `dip/direct-instantiation`    | SOLID     | Direct construction of a non-standard dependency                       | info    |
| `dry/exact-duplicate`         | DRY       | Two or more functions share a body with at least four statements       | warning |
| `kiss/cyclomatic-complexity`  | KISS      | Function complexity exceeds 10                                         | warning |
| `kiss/nesting-depth`          | KISS      | Control flow nests deeper than four levels                             | warning |
| `yagni/unused-export`         | YAGNI     | Public function or class has no matching reference in the analyzed set | warning |
| `yagni/single-impl-interface` | YAGNI     | An interface has exactly one implementation                            | info    |

Each finding also reports its confidence. Framework-aware rules and standard library exclusions currently apply to TypeScript/JavaScript. Go and Python currently receive language-neutral rules based on extracted syntax facts.

## AI agent integration

```sh
npx @diego22rct/tenets install [path]
```

Adds guidance to `AGENTS.md` and `CLAUDE.md` telling coding agents to run Tenets after a task or before committing. If an agent identifies a false positive, the guidance asks it to report the rule ID, framework, code snippet, and explanation in [GitHub Issues](https://github.com/Diego22rct/tenets/issues), instead of introducing a code workaround.

## Programmatic JavaScript API

The package root still exports the existing TypeScript API for JavaScript consumers. That API currently analyzes TypeScript and JavaScript; polyglot support is available through the CLI.

```ts
import { analyze, detectProjectFrameworks } from "@diego22rct/tenets";

const result = await analyze({ path: "./src" });
```

## Current limitations

- Configuration files and custom rule thresholds are not supported yet.
- Java, C#, Dart, and Rust adapters are not enabled in the CLI release.
- Framework detection is limited to TypeScript/JavaScript project metadata and imports.

## License

MIT
