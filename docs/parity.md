# rustvim Parity Checklist (vs `ruvim`)

`../ruvim` の docs / 実装を基準に、Rust 側の追従状況を追うためのチェックリスト。

- 方針:
  - `docs/todo.md` は「次に実装する順番」
  - `docs/parity.md` は「追従漏れがないかの監査」
  - 当面は `cargo` 前提 / バイナリ配布後回し / DSL 後回し（`init.ex` + `:command` + 将来の `stdio/RPC`）
- ステータス:
  - `DONE`: 最小実装まで追従済み
  - `PARTIAL`: 一部実装済み（精度/入口/周辺が未完）
  - `TODO`: 未着手
  - `N/A`: Ruby 固有で Rust 版は直接追従しない

## Sources

- `../ruvim/docs/binding.md`
- `../ruvim/docs/command.md`
- `../ruvim/docs/spec.md`
- `../ruvim/docs/config.md`
- `../ruvim/docs/vim_diff.md`

## binding.md

- `PARTIAL` Normal mode coverage
- `PARTIAL` count / operator-pending / text object breadth
- `PARTIAL` Command-line mode details (history/completion minimal)
- `TODO` Visual block (`Ctrl-v`)

## command.md

- `DONE` Core Ex (`w/q/e/help/commands/buffers/split/tab/qf/loc` minimal)
- `DONE` `:wincmd {char}` minimal
- `DONE` `:command` minimal (define/list/execute)
- `DONE` `:!` minimal (shell exit/output summary)
- `PARTIAL` `:s` / `:%s` (literal + minimal range + `g`)
- `PARTIAL` `:grep` / `:lgrep` (aliased to `vimgrep` / `lvimgrep`)
- `PARTIAL` `:make` (placeholder message only)
- `PARTIAL` `:cfile` (placeholder message only)
- `N/A` `:ruby` / `:rb` (Rust plugin/script bridge plan instead)

## spec.md

- `DONE` Buffer / Window / Editor split
- `DONE` split/tab minimal state + TUI rendering
- `PARTIAL` command model / registry separation
- `PARTIAL` CLI options (`--clean`, `-u` minimal behavior; `-S`, `-q`, `-d` placeholder accept)
- `TODO` resize (`SIGWINCH`)
- `TODO` keymap layering
- `PARTIAL` init/config load (Ex-based `init.ex` minimal)
- `TODO` grapheme/width precision
- `TODO` encoding strategy beyond UTF-8 baseline
- `TODO` syntax highlight
- `PARTIAL` testing breadth (unit strong, render/CLI integration weak)

## config.md

- `DONE` `:set`, `:setlocal`, `:setglobal` entry (minimal)
- `PARTIAL` option coverage (`wrap/number/rnu/ic/scs/hls/tabstop/filetype`)
- `PARTIAL` short names (`nu/rnu/ic/scs/hls/ts/ft`)
- `PARTIAL` `:set all` (summary only)
- `TODO` advanced `:set` syntax (`+=`, `-=`, `^=`, `&`, `<`, ...)
- `TODO` persistent config/init loading
- `N/A` Ruby `ConfigDSL` direct compatibility

## vim_diff.md

- `PARTIAL` daily-use editing gaps mostly minimized, precision gaps remain
- `PARTIAL` CLI diff (`--clean` / `-u` minimal, others placeholder)
- `PARTIAL` option diff (some short names, advanced syntax missing)
- `TODO` display/terminal precision (resize/width/render detail)
- `TODO` persistence (session/undofile etc.)

## Next Audit Pass

- Re-check after each milestone:
  - CLI behavior changes
  - option system changes
  - search/substitute changes
  - display/terminal changes
