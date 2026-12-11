# Research: Regex Semantics & File Walking / `.gitignore` Parity (`typescript-adapter.ts` -> Rust)

This document audits every regular expression and every file-discovery / `.gitignore` rule in [`src/core/adapter/typescript-adapter.ts`](../../src/core/adapter/typescript-adapter.ts), comparing JavaScript (`RegExp`, npm `ignore ^7.0.6`) with Rust (`regex`, `fancy-regex`, `ignore`).

---

## 1. Regex Audit in `typescript-adapter.ts`

There are **5 regex literals** in the entire file (zero `new RegExp(...)` calls):

| Line | JS Pattern | Target | Flags | Complexity / Risk |
|---|---|---|---|---|
| `:477` | `/^[A-Z]/` | `node.name.text` (identifier) | none | Trivial ASCII prefix check |
| `:611` | `/^(page\|layout\|template\|loading\|error\|global-error\|not-found\|default)\.(tsx\|ts\|jsx\|js)$/i` | `fileName` (already `.toLowerCase()` at `:457`) | `i` | Pure literal alternation |
| `:614` | `/^route\.(tsx\|ts\|jsx\|js)$/i` | `fileName` (already lowercased) | `i` | Pure literal alternation |
| `:626` | `/^middleware\.(tsx\|ts\|jsx\|js)$/i` | `fileName` (already lowercased) | `i` | Pure literal alternation |
| `:629` | `/^instrumentation\.(ts\|js)$/i` | `fileName` (already lowercased) | `i` | Pure literal alternation |

### Why Lines 611–629 Do **Not** Need `fancy-regex` (or Even `regex`)
- None of the 5 patterns use lookaround (`(?=...)`, `(?!...)`, `(?<=...)`, `(?<!...)`), backreferences (`\1`), or Perl character classes (`\w`, `\d`, `\s`, `\b`).
- `fileName` is already lowercased via `path.basename(normFile).toLowerCase()` at `:457`, making `/i` redundant.
- **Zero-dependency Rust replacement** (faster, zero compile-time/runtime regex overhead, 100% identical semantics):
  ```rust
  // Line 477: /^[A-Z]/.test(name)
  let starts_upper_ascii = name.as_bytes().first().is_some_and(u8::is_ascii_uppercase);

  // Lines 611-631: split_once('.') on lowercased file_name
  fn split_name_ext(lower_file_name: &str) -> Option<(&str, &str)> {
      let (stem, ext) = lower_file_name.rsplit_once('.')?;
      Some((stem, ext))
  }
  // e.g., matches!(ext, "tsx" | "ts" | "jsx" | "js") && matches!(stem, "page" | "layout" | ...)
  ```
- If you still prefer compiled regexes, standard **`regex = "1.13.2"`** ([crates.io/crates/regex](https://crates.io/crates/regex), [docs.rs/regex](https://docs.rs/regex/)) handles all 5 natively in guaranteed linear time `O(n)`. `fancy-regex` is unnecessary.

---

## 2. JS `RegExp` vs Rust `regex` / `fancy-regex` Reference

For any future regexes ported elsewhere in the codebase, watch these semantic divergences:

| Dimension | JavaScript `RegExp` (ECMA-262) | Rust `regex` (`1.13.2`) | Rust `fancy-regex` |
|---|---|---|---|
| **Engine & Time** | Backtracking (ReDoS possible) | Finite automata (NFA/DFA), guaranteed `O(n)` | Delegates to `regex`, backtracks only when needed |
| **Lookaround & Backrefs** | Supported (`(?=)`, `(?! )`, `(?<=)`, `(?<!)`, `\1`) | **Unsupported** (compile error) | Supported (variable lookbehind via `variable-lookbehinds` feature) |
| **`\w`, `\d`, `\s`, `\b`** | **ASCII-only** (`[A-Za-z0-9_]`, `[0-9]`, etc.), even with `/u` (except `\s` includes Unicode whitespace) | **Unicode by default** (`\d` = `\p{Nd}`, `\w` = Unicode word chars, `\b` = Unicode boundary) — **TRAP!** | Same as `regex` (Unicode by default) |
| **Opting into JS ASCII classes** | Default | Prefix pattern with `(?-u)` or use `[0-9]` / `[A-Za-z0-9_]` explicitly | Same (`(?-u)`) |
| **Case-insensitivity (`/i`)** | Without `/u`: legacy JS case folding; with `/u`: Unicode simple case folding | `(?i)` uses Unicode case folding by default (e.g. `k` matches Kelvin `K` `\u{212A}`, `s` matches `ſ` `\u{017F}`) — use `(?i-u)` for strict ASCII | Same as `regex` |
| **Multiline (`^`/`$`)** | `/m` flag; line terminators are `\n`, `\r`, `\u2028`, `\u2029` | `(?m)` flag; matches `\n` (and `\r\n` with `(?R)` / `crlf(true)`) | Same as `regex` |
| **DotAll (`.`)** | `/s` matches all chars; without `/s` excludes `\n`, `\r`, `\u2028`, `\u2029` | `(?s)` matches `\n`; without `(?s)` excludes only `\n` (**matches `\r`!**) | Same as `regex` |
| **Indices** | UTF-16 code units | UTF-8 byte offsets | UTF-8 byte offsets |

Primary docs: [docs.rs/regex (Syntax)](https://docs.rs/regex/latest/regex/#syntax), [docs.rs/fancy-regex](https://docs.rs/fancy-regex/latest/fancy_regex/).

---

## 3. File Discovery & `.gitignore` Audit in `typescript-adapter.ts`

### 3.1 Exact Current Behavior

1. **`isSourceFileName(name)` (`typescript-adapter.ts:865-868`)**:
   - Returns `false` if `name.endsWith('.d.ts')`.
   - Returns `true` iff `name.endsWith('.ts') || name.endsWith('.tsx')` (case-sensitive; `.mts`, `.cts`, `.js`, `.jsx` are excluded).

2. **`findProjectRoot(targetPath)` (`typescript-adapter.ts:870-894`)**:
   - Resolves `targetPath` to an absolute path. If it exists and is a directory, starts there; otherwise starts at `path.dirname(resolved)`.
   - Walks upward until `package.json`, `tsconfig.json`, or `.git` exists in `currentDir`.
   - Falls back to the initial directory if filesystem root is reached.

3. **`EXCLUDED_DIRECTORY_NAMES` (`typescript-adapter.ts:896-907`)**:
   - Hardcoded set of 10 names:
     `node_modules`, `.git`, `dist`, `build`, `out`, `.next`, `.turbo`, `coverage`, `.vercel`, `.cache`.
   - Checked against `entry.name` during `walkDirectory` (`:929`), pruning entire subtrees before recursing.

4. **`findSourceFiles(rootPath)` & `walkDirectory(dirPath)` (`typescript-adapter.ts:909-938`)**:
   - Resolves `rootPath` (`path.resolve`).
   - **Single-file fast path (`:912-914`)**: If `rootPath` is a file, returns `[resolvedRootPath]` if `isSourceFileName`, else `[]` — **bypasses both `EXCLUDED_DIRECTORY_NAMES` and `.gitignore`**.
   - **Directory walk (`:926-938`)**:
     - Uses `fs.readdirSync(dirPath, { withFileTypes: true })`.
     - **Hidden files/dirs are NOT skipped** (other than `.git`, `.next`, `.turbo`, `.vercel`, `.cache` in `EXCLUDED_DIRECTORY_NAMES`). E.g., `.storybook/main.ts` or `.config/foo.ts` **are** included!
     - **Symlinks are NOT followed**: `fs.Dirent.isDirectory()` and `isFile()` both return `false` for symbolic links in Node.js.
     - **Traversal order**: follows `readdirSync` order (OS-dependent; deterministic sorting is advisable if cross-platform snapshot parity is needed).

5. **`.gitignore` handling (`loadGitignoreFilter`, `:940-945`; filtering, `:917-923`)**:
   - Uses npm **`ignore` `^7.0.6`** (`package.json:31`).
   - Loads **only** `<resolvedRootPath>/.gitignore` if it exists.
   - Does **not** load parent `.gitignore` files, nested subdirectory `.gitignore` files, `.git/info/exclude`, global gitignore, or `.ignore` / `.rgignore`.
   - Works **even when no `.git` directory exists** (e.g., temp test fixtures!).
   - Filters each candidate by computing `path.relative(resolvedRootPath, file).replaceAll('\\', '/')` and testing `!gitignoreFilter.ignores(relativePath)`.

---

## 4. npm `ignore` (`^7.0.6`) vs Rust `ignore` (`0.4.34`) — Semantic Traps

Latest Rust crate: **`ignore = "0.4.34"`** ([crates.io/crates/ignore](https://crates.io/crates/ignore), [docs.rs/ignore](https://docs.rs/ignore/latest/ignore/)).

### Trap 1: `WalkBuilder` Defaults Diverge Sharply from `typescript-adapter.ts`
Using `ignore::WalkBuilder::new(root).build()` out of the box will **break parity** in 6 ways:

| Behavior | `typescript-adapter.ts` (npm `ignore`) | `ignore::WalkBuilder` defaults |
|---|---|---|
| Hidden files/dirs (e.g. `.storybook/`) | **Included** (unless in `EXCLUDED_DIRECTORY_NAMES` or `.gitignore`) | **Ignored** (`hidden(true)`) |
| `.gitignore` without `.git` dir | **Applied** | **Ignored** (`require_git(true)`!) |
| Parent directory `.gitignore` | **Not read** | **Read** (`parents(true)`) |
| Nested subdirectory `.gitignore` | **Not read** | **Read** |
| Global gitignore & `.git/info/exclude` | **Not read** | **Read** (`git_global(true)`, `git_exclude(true)`) |
| `.ignore` / `.rgignore` files | **Not read** | **Read** (`ignore(true)`) |

### Trap 2: Recommended Exact-Parity Rust Pattern
Do **not** use `WalkBuilder`'s gitignore walker; instead combine a simple recursive `std::fs::read_dir` (or `walkdir` with `follow_links(false)`) with **`ignore::gitignore::GitignoreBuilder`** ([docs.rs/ignore/gitignore](https://docs.rs/ignore/latest/ignore/gitignore/struct.GitignoreBuilder.html)):

```rust
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use std::path::Path;

fn load_gitignore(root: &Path) -> Option<Gitignore> {
    let gitignore_path = root.join(".gitignore");
    if !gitignore_path.is_file() {
        return None;
    }
    let mut builder = GitignoreBuilder::new(root);
    builder.add(gitignore_path); // returns Option<Error> for non-fatal parse warnings
    builder.build().ok()
}

// When filtering each candidate file (with path under `root`):
// Use `matched_path_or_any_parents(file, false).is_ignore()` so rules like
// `generated/` or `foo` match files inside ignored directories too!
```

### Trap 3: `matched` vs `matched_path_or_any_parents`
- npm `ignore().ignores("generated/foo.ts")` returns `true` for a `.gitignore` rule `generated/` because it tests parent path prefixes automatically.
- In Rust `ignore::gitignore::Gitignore`, `matcher.matched(path, false)` only tests `path` itself and will **miss** parent-directory rules like `generated/`!
- **Fix**: Always call **`matcher.matched_path_or_any_parents(path, false).is_ignore()`** (and ensure `path` is rooted under the exact `root` passed to `GitignoreBuilder::new(root)`).

### Trap 4: Windows Paths & Verbatim Prefixes (`\\?\`)
- `std::fs::canonicalize` on Windows returns extended-length verbatim paths (`\\?\C:\...`), which breaks:
  1. `Location.file` and `Fact.id` string parity with Node's `path.resolve` (`C:\...`).
  2. Prefix matching in `GitignoreBuilder::new(root)` if `root` and `file` mix verbatim and non-verbatim prefixes.
- **Fix**: Resolve paths with `std::path::absolute(path)` (stabilized in Rust 1.79) instead of `canonicalize`, matching Node's `path.resolve` (no symlink resolution, no `\\?\` prefix).
- When checking framework path patterns (`normFile.includes('/app/')`, `normFile.endsWith('.component.ts')`, `:456-631`), normalize `\` -> `/` on the string copy while preserving the OS-native path in `Location.file` / `Fact.id` (matching TS `:456` vs `:160`).
- **Windows symlink check**: In `std::fs::DirEntry`, `entry.file_type()?` uses `lstat` (does not follow symlinks), so `ft.is_dir()` and `ft.is_file()` both return `false` for symlinks — matching Node's `fs.Dirent` behavior identically.
