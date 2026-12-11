# Port map: best-practices

2 of 6 units have a Rust port; no original changed since it was recorded.

## Ports

| Unit | Crate | In Rust | Kept in the original | Cases | Last diff | Original |
| --- | --- | --- | --- | ---: | ---: | --- |
| `src/cli/` | `rust/cli-rs` | `isSubcommand`, `looksLikeSubcommand`, `unknownCommandMessage`, `parseCliArgs`, `runCli` | - | 33 | 33/33 | unchanged |
| `src/core/` | `rust/core-rs` | `analyze`, `detectProjectFrameworks`, `computeScore` | - | 633 | 633/633 | unchanged |

## Whole app

| Glue | Runs |
| --- | --- |
| `rust/app/src/units/cli.rs` | Rust only |

## Not ported yet

In the order `analyze` suggests.

| Unit | Status | Lines | Exports | Readiness |
| --- | --- | ---: | ---: | ---: |
| `src/cli/formatters/` | ready | 97 | 4 | 100 |
| `src/cli/commands/` | ready | 127 | 4 | 92 |
| `src/core/rules/` | ready | 286 | 8 | 90 |
| `src/core/adapter/` | ready | 855 | 5 | 67 |

Regenerate with `rust-anything map --write`. Commit this file: when the original changes upstream, the next map marks every port whose recording it outdated.
