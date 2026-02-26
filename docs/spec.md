# rustvim 仕様（現状 + 方針）

## 目的

`rustvim` は `../ruvim`（Ruby 実装）の仕様を参照しつつ、Rust で Vim ライクなターミナルエディタを作るプロジェクトです。

現時点の方針:

- 先に「編集コア」を固める
- TUI/raw mode は後から差し替え可能にする
- `docs/` を仕様と実装差分の記録として先に育てる

## 現在の実装範囲（2026-02-26）

現状は **最小 raw mode TUI + REPL fallback** です。

- `Buffer`（行配列 + path + modified フラグ）
- `Window`（cursor / scroll state）
- `Editor`（mode, status, current buffer/window）
- `stty` ベース raw mode（依存 crate なし）
- ANSI 描画ループ（単一 window）
- mode:
  - Normal
  - Insert
  - Visual（最小）
  - Command-line（Ex / 検索）
- Ex コマンド（最小）
  - `:w`, `:q`, `:q!`, `:wq`, `:e`, `:help`, `:commands`
  - `:set wrap` / `:set nowrap`（最小）
  - `:set all`（最小: 簡易一覧）, `:set nu/rnu/ic/scs/hls/ts=/ft=`（最小 short names）
  - `:setlocal`（最小: `:set` 相当）, `:setglobal`（placeholder）
  - `:ls`, `:buffers`, `:bnext`, `:bprev`, `:buffer`, `:bdelete`（最小、`!` は一部対応）
  - `:tabs`, `:split`, `:vsplit`, `:tabnew`, `:tabnext`, `:tabprev`, `:tabfirst`, `:tablast`, `:tabrewind`, `:tabclose {N}`, `:tabonly`, `:tabmove`（最小 state）
- `:vimgrep /pattern/`, `:grep /pattern/`, `:copen`, `:cclose`, `:cnext`, `:cprev`（最小 quickfix）
- `:lvimgrep /pattern/`, `:lgrep /pattern/`, `:lopen`, `:lclose`, `:lnext`, `:lprev`（最小 location list）
  - `:close`, `:only`, `:wincmd {char}`, `:tabclose`, `:marks`, `:jumps`（最小）
  - `:registers`, `:reg`（最小）
  - `:command[!] {Name} {rhs}` / `:command`（最小: user Ex command）
  - `:! {cmd}`（最小 shell 実行。exit code + 先頭行を status 表示）
  - `:make [args]`, `:cfile [file]`（placeholder）
- Normal mode（最小）
  - 移動: `h j k l`, `0 ^ $`, `w b e`, `f F t T ; ,`, `%`, `gg`, `G`, `H M L`, `gt`, `gT`（tab は最小）
  - 挿入: `i a A I o O`
  - 編集: `x`, `r<char>`, `dd`, `dh`, `dl`, `d$`, `dw`, `db`, `dj`, `dk`, `yy`, `yw`, `yb`, `p`, `P`, `cc`, `ch`, `cl`, `c$`, `cw`, `cb`, `D`, `C`, `Y`, `s`, `S`, `J`, `~`（最小）
  - 画面位置: `zz`, `zt`, `zb`（最小 recenter）
  - 終了: `ZZ`, `ZQ`（最小）
  - text object（最小）: `iw/aw`, `ip/ap`, `i"/a"`, ``i`/a` ``, `i)/a)`, `i]/a]`, `i}/a}` を `d/y/c/visual` の一部で使用可
  - Undo/Redo: `u`, `Ctrl-r`（最小）
  - repeat: `.`（最小。現状は `x`, `dd`, `d{motion}` の一部, `p/P`, `r<char>`）
  - 検索: `/`, `?`, `n`, `N`, `*`, `#`, `g*`, `g#`（最小・文字列検索）
  - `gf`: カーソル下のファイル名を新しい buffer として開く（最小）
  - Visual: `v`, `V`, 移動, `y`, `d`（最小）
  - Window: `Ctrl-w w/W/h/j/k/l/p/t/b`, `Ctrl-w <C-w>`, `Ctrl-w s`, `Ctrl-w v`, `Ctrl-w o`, `Ctrl-w =`（最小）
  - marks/jumps: `m{a-zA-Z}`, `'mark`, `` `mark ``, `Ctrl-o`, `Ctrl-i`（最小）
  - alternate buffer（最小）: `Ctrl-^` / `Ctrl-6` で `#` に切替
  - register prefix（最小）: `\"a`, `\"A`, `\"_`, `\"0`, `\"1`..`\"9` を `y/d/c/x/p` の一部で利用可
  - macro（最小）: `q{reg}`, `@{reg}`, `@@`（named macro + count, 再帰深さ制限あり。named register と部分共有）
  - quickfix/location list/tabs buffer: `Enter` で選択ジャンプ（最小）
  - count: 一部対応（`3j`, `2x`, `3dd`, `3gg` など）
  - operator-pending count（最小）: `d2w`, `3dw`, `y2w`, `c2w` など `w/b` 系の一部
  - 画面移動: `Ctrl-d`, `Ctrl-u`, `Ctrl-f`, `Ctrl-b`（最小）
  - スクロール: `Ctrl-e`, `Ctrl-y`（最小。`wrap` 時はカーソル移動フォールバック）
  - `:` `/` `?` で command-line mode

## コア設計（現状）

### Buffer

- テキスト本体を保持
- 表示状態は持たない
- 構造:
  - `lines: Vec<String>`
  - `path: Option<PathBuf>`
  - `modified: bool`
  - `readonly`, `modifiable`

当面は `Vec<String>` で実装し、将来 `piece table` を検討します。

### Window

- `buffer_id`
- `cursor_x`, `cursor_y`
- `row_offset`, `col_offset`

現状 UI は単一 window ですが、構造は split 前提で分離しています。

### Editor

- buffers 管理
- windows / current window（最小）
- tabs / current tab（最小）
- mode
- status message
- command-line state
- quit flag

## 入力モデル（現状）

通常起動では raw mode を使います（`stty raw -echo min 0 time 1`）。

- 生バイト入力を `ByteDecoder` が `Key` に変換
- `ESC [ A/B/C/D` を矢印キーとして解釈
- `ESC` 単体は timeout flush で確定

`--repl` ではキー列を投入する line-based fallback を使います。

- `ihello<Esc>`
- `:w`
- `.keys gg0i// <Esc>`

`<Esc>`, `<CR>`, `<BS>`, `<Left>`, `<Right>`, `<Up>`, `<Down>`, `<C-r>` などを解釈します。

CLI 起動オプションは最小実装で、`--repl` / `--tui` に加えて `--clean`, `-u`, `-S`, `-q`, `-d` を
受理します。現状は:

- `--clean`: init 読み込みをスキップ
- `-u {path|NONE}`: Ex ベース init (`init.ex`) の指定 / 無効化
- `-S`, `-q`, `-d`: placeholder 受理 + 未実装通知

設定ファイルの最小実装として、`~/.config/rustvim/init.ex` を起動時に読み込みます
（空行/コメント行は無視、各行を Ex として実行）。

command-line mode は履歴/補完を最小実装しています。

- `Up`: 直近履歴を再利用（Ex / 検索は別履歴）
- `Down`: 入力をクリア
- `Tab`: Ex のコマンド名 + `:set*` option 名（short name 含む `nu/ts=/ft=` など）を先頭一致で補完（最小）

## Ex 実行系（現状）

`src/ex.rs` で最小パーサ + 実行を持ちます。

- `:w [path]`
- `:q[!]`
- `:wq [path]`
- `:e[!] [path]`
- `:e #`（最小: alternate buffer へ切替）
- `:wa` / `:wall`（最小）
- `:qa[!]` / `:qall[!]`（最小）
- `:wqa` / `:wqall` / `:xa` / `:xall`（最小）
- `:x` / `:xit`（最小）
- `:help`
- `:commands`
- `:registers` / `:reg`
- `:noh` / `:nohlsearch`（最小）
- `:tabs`（`[Tabs]` で `Enter` ジャンプ最小）
- `:only`（最小: current tab の他 window を閉じる）
- `:tabfirst` / `:tablast` / `:tabrewind`（最小）
- `:tabnext {N}`（最小: tab番号ジャンプ）, `:tabprev {N}`（最小: count回戻る）, `:tabclose {N}`（最小）
- `:tabonly`, `:tabmove`（最小。`tabmove 0|{N}` / `tabmove +/-N` は移動後位置指定）
- `:set`（`wrap`, `number`, `relativenumber`, `ignorecase`, `smartcase`, `hlsearch`, `tabstop`, `filetype` の最小実装）
- `:s/.../.../`, `:%s/.../.../g`, `:{range}s/.../.../[g]`（最小, literal 置換。range は `.`, `$`, `N`, `%`, `a,b` のみ）
- `:buffer #`, `:bdelete #`（alternate buffer 指定の最小）
- `:bnext!`, `:bprev!`, `:buffer!`, `:bdelete!`（最小: modified buffer abandon）
- 表示系の一部（`help/commands/marks/jumps/registers/copen/lopen`）は仮想 buffer を開く
- `:copen` / `:lopen` は既存 window を潰さず、最小の horizontal split で list buffer を開く（再実行時は再利用）

将来は `../ruvim/docs/spec.md` の `CommandRegistry` / `ExCommandRegistry` に近い構造へ寄せます。

## Rust 拡張機能方針（初期案）

Ruby DSL はそのまま移植しません。Rust 版では以下の段階を想定します。

前提（採用方針）:

- 当面は `cargo` 前提で進める
- バイナリ配布は後回し
- DSL は後回し（`init.ex` + `:command` + 将来の `stdio/RPC` を優先）

1. **静的 plugin（最初）**
   - `Plugin` trait を実装した型をアプリにリンク
   - `CommandRegistry` へ内部コマンド登録
   - コンパイルは必要だが API は型安全

2. **外部プロセス連携（次段階）**
   - `:!` ではなく専用 RPC/stdio bridge を持つ
   - 再コンパイルなしでスクリプト拡張可能

3. **WASM / dylib（要検討）**
   - 配布・ABI・安全性の整理が必要
   - いきなりやると実装速度が落ちるので後回し

「Rust で拡張を書けると良いがコンパイルが面倒」という懸念には、まずは静的 plugin + 将来 script bridge で対応する想定です。

## `ruvim` との主要差分（現状）

- raw mode + ANSI 描画: 最小実装あり（単一 window, `stty` 依存）
- Visual mode: 最小実装あり（charwise は単一行中心）
- undo/redo: 最小実装あり（現状 1キー単位）
- 検索: 最小実装あり（文字列検索。Vim regex 互換なし）
- operator-pending: 一部実装（`d` に `h/l/$/w/b/j/k` + text object一部、`y`/`c` も限定）
- register: 最小実装あり（unnamed / named / `0` / `1-9` / `"_` の基礎。clipboard backend 未実装）
- `:registers` / `:reg`: 最小実装あり（register/macro 一覧の仮想 buffer。表示形式は暫定）
- macro: 最小実装あり（named macro / `@@` / count。record時に named register へ反映 + `@{reg}` の register fallback あり。完全共有は未実装）
- alternate buffer (`#`): 最小実装あり（`:buffer #`, `:bdelete #`, `:e #`, `Ctrl-^` / `Ctrl-6`）
- `.` repeat: 最小実装あり（対象限定）
- count: 一部実装（operator-pending count は `w/b` 系を中心に一部対応）
- alias/便利キー: `D C Y s S J ~ gt gT` を最小実装
- 画面移動/終了 alias: `H M L`, `zz/zt/zb`, `ZZ/ZQ` を最小実装
- Ex: `tabfirst/tablast/tabrewind`, `tabnext {N}`, `tabprev {N}` を最小実装
- Ex: `tabs`, `tabclose {N}`, `tabonly`, `tabmove` を最小実装
- Ex bang: `bnext!/bprev!/buffer!/bdelete!` を最小実装（modified guard 回避）
- `bdelete` 後の buffer id 参照更新（最小）: 他 tab/window + quickfix/location/jumps/marks を再マップ/削除
- Ex write/quit aliases: `wa/qa/wqa/x` 系を最小実装
- keymap layering: 未実装（設計のみ）
- split/tab: 内部 state + Ex/一部 key + 複数ペイン描画を最小実装
- wrap option: 最小実装（window-local 相当、描画は文字数ベース）
- number / relativenumber option: 最小実装（window-local 相当）
- ignorecase / smartcase / hlsearch / tabstop / filetype: 最小実装あり（挙動は限定）
- config / plugin loader: 未実装
- help/commands/marks/jumps: 仮想 buffer の最小実装あり
- quickfix: 最小実装あり（一覧バッファ + `Enter` ジャンプ最小。`copen/cclose` の split 開閉は最小実装、専用 window 管理はまだ粗い）
- location list: 最小実装あり（一覧バッファ + `Enter` ジャンプ最小。`lopen/lclose` の split 開閉は最小実装、専用 window 管理はまだ粗い）

## 実装ファイル（現状）

- `src/buffer.rs`
- `src/window.rs`
- `src/editor.rs`
- `src/ex.rs`
- `src/keys.rs`
- `src/terminal.rs`
- `src/tui.rs`
- `src/commands.rs`
- `src/plugin.rs`
- `src/main.rs`（TUI + REPL fallback）
