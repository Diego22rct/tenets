# Migration Map — `tenets` Whole-App Rust Port

## Goal

Rewrite `@diego22rct/tenets` into a standalone pure Rust CLI binary (`rust/app`) with byte-for-byte equivalence to the TypeScript CLI, keeping the original TypeScript implementation in place as reference.

## Decisions Index (`rust/DECISIONS.md`)

- **ADR-001**: Standalone pure Rust CLI binary (no JS/napi bindings post-lift)
- **ADR-002**: `oxc_parser` + `ignore` + `owo-colors` as crate replacements
- **ADR-003**: Two-wave port matching tangled module groups
- **ADR-004**: Byte-for-byte CLI equivalence bar
- **ADR-005**: Portable stable Rust verified on Windows (`x86_64-pc-windows-msvc`)
- **ADR-006**: Checkpoint after each wave; keep TS original as reference

## Research Topics (`rust/research/`)

- `rust/research/oxc-parser.md` — `oxc_parser` AST mapping vs TypeScript 7 `unstable/ast`, 1-based line/column calculation, decorators, TSX, and body signature normalization.
- `rust/research/regex-and-ignore.md` — Regexes in `typescript-adapter.ts` (JS regex semantics vs Rust `regex`/`fancy-regex`) and `ignore` crate `.gitignore` parity.

## Units

| Wave | Piece / Unit | Source Paths | LOC | State | Notes |
| ---: | --- | --- | ---: | --- | --- |
| 0 | `core` | `src/core/`, `src/core/adapter/`, `src/core/rules/` | 1,425 | `done (gate pass, 633/633 diff)` | Tangled core: AST adapter (`oxc_parser`), framework detection, score, 8 rules, `analyze()` |
| 1 | `cli` | `src/cli/`, `src/cli/commands/`, `src/cli/formatters/` | 329 | `done (lifted, 262/262 replay, 0% fallback)` | Pure Rust binary lifted in `rust/app` (`cargo test` runs all 262 trycmd cases) |

## Open Questions

None. All Round 1 decisions are settled.

## Out of Scope

- Maintaining `@diego22rct/tenets` npm JS programmatic exports via napi-rs after lift (ADR-001).
- Changing CLI output wording or `install` `AGENT_RULE` text before lift (ADR-004).
- Adding new rules or config-file support during the migration.
