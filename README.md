# rustvim

`../ruvim`（Ruby 実装）の仕様を参照しながら作る Rust 製 Vim ライクエディタです。

現状は **編集コア + 最小 raw mode TUI** のプロトタイプです。

## 実行

```bash
cargo run
```

ファイルを開く:

```bash
cargo run -- path/to/file.txt
```

REPL を明示起動（raw mode なし）:

```bash
cargo run -- --repl
```

CLI 互換オプション（最小）:

- `--clean`（init 読み込みをスキップ）
- `-u {path|NONE}`（Ex ベース init ファイル指定 / 無効化）
- `-S [session]`
- `-q {errorfile}`
- `-d`

## 使い方（現状）

- 既定は raw mode TUI（最小）
- `--repl` では入力行を「キー列」として解釈
  - 例: `ihello<Esc>`
  - 例: `osecond line<Esc>`
- `:w` のように `:` から始めると Ex を直接実行
- `.help` で REPL ヘルプ
- command-line mode の `Up` で直近履歴を再利用（最小）
- `~/.config/rustvim/init.ex` を起動時に読み込み（最小: Ex 行ベース, `--clean` / `-u` で制御）

## 現状の主な機能

- `Buffer` / `Window` / `Editor` の分離
- Normal / Insert / Command-line（最小）
- raw mode + ANSI 描画（最小）
- `w`, `b`, `e`（簡易）
- `f`, `F`, `t`, `T`, `;`, `,`, `%`（最小, 行内文字移動 + 括弧ジャンプ）
- `H`, `M`, `L`（最小: 画面上部/中央/下部行へ移動）
- `D`, `C`, `Y`, `s`, `S`（最小 alias）
- `J`（最小 join lines）
- `~`（最小 swapcase, count 対応）
- `zz`, `zt`, `zb`（最小 recenter）
- `ZZ`, `ZQ`（最小）
- `yy`, `p`, `P`（最小）
- `u`, `Ctrl-r`（最小。現状は 1キー単位 undo）
- `.`（最小 repeat: `x`, `dd`, `d{motion}` の一部, `p/P`, `r<char>`）
- `/`, `?`, `n`, `N`（最小検索）
- `*`, `#`, `g*`, `g#`（単語検索, 最小。現状は文字列検索ベース）
- `gf`（カーソル下ファイルを開く, 最小）
- `cc`, `ch`, `cl`, `c$`, `cw`, `cb`（最小 change）
- `dw`, `db`, `dj`, `dk`, `yw`, `yb`（簡易 operator）
- text object（最小）: `iw/aw`, `ip/ap`, `i\"/a\"`, ``i`/a` ``, `i)/a)`, `i]/a]`, `i}/a}` を `d/y/c/visual` の一部で使用可
- `r<char>`（最小。count 対応）
- `v`, `V` + 移動 + `y`/`d`（最小 Visual。単一行charwise + linewise）
- `:w`, `:q`, `:q!`, `:wq`, `:e`, `:help`
- `:wa`, `:wall`, `:qa`, `:qall`, `:wqa`, `:wqall`, `:x`, `:xit`（最小）
- command-line 履歴（`Up` で直近, `Down` でクリア, 最小）
- command-line `Tab`（最小: Ex コマンド名 + `:set*` option 名の先頭一致補完）
- `:commands`（最小）
- `:set wrap` / `:set nowrap`（最小）
- `:noh` / `:nohlsearch`（最小）
- `:setlocal`（最小: `:set` と同等）, `:setglobal`（placeholder）
- `:ls`, `:buffers`, `:bnext`, `:bprev`, `:buffer`, `:bdelete`（最小）
- `[Buffers]` で `Enter` ジャンプ（最小）
- `:bnext!`, `:bprev!`, `:buffer!`, `:bdelete!`（最小: modified buffer の abandon 許可）
- alternate buffer（`#`）最小: `:buffer #`, `:bdelete #`, `:e #`, `Ctrl-^` / `Ctrl-6`
- `:tabs`, `:split`, `:vsplit`, `:tabnew`, `:tabnext`, `:tabprev`, `:tabfirst`, `:tablast`, `:tabrewind`, `:tabclose {N}`, `:tabonly`, `:tabmove`（最小 state）
- `:tabnext {N}`（最小: tab番号ジャンプ）, `:tabprev {N}`（最小: count回戻る）, `:tabmove 0|{N}` / `:tabmove +/-N`（最小: 移動後位置指定）
- `[Tabs]` で `Enter` ジャンプ（最小）
- `:vimgrep /pat/`, `:grep /pat/`, `:copen`, `:cclose`, `:cnext`, `:cprev`（最小 quickfix）
- `:lvimgrep /pat/`, `:lgrep /pat/`, `:lopen`, `:lclose`, `:lnext`, `:lprev`（最小 location list）
- `:close`, `:only`, `:wincmd {char}`, `:tabclose`, `:marks`, `:jumps`（最小）
- `:command[!] {Name} {rhs}` / `:command`（最小: user Ex command 定義/一覧/実行）
- `:! {cmd}`（最小 shell 実行。status に exit code / 先頭行を表示）
- `:make [args]`, `:cfile [file]`（placeholder）
- `:registers` / `:reg`（最小, register/macro 一覧の仮想 buffer）
- `:help`, `:commands`, `:marks`, `:jumps`, `:registers`, `:copen`, `:lopen` は仮想 buffer 表示（最小）
- `[Quickfix List]` / `[Location List]` で `Enter` ジャンプ（最小）
- `Ctrl-w w/W/h/j/k/l/p/t/b`, `Ctrl-w <C-w>`, `Ctrl-w s/v`, `Ctrl-w =`（最小）
- `Ctrl-w o`（最小: only）
- `Ctrl-w T`（最小: current window を新 tab へ）
- `gt`, `gT`（最小 tab 移動, count 対応）
- count 一部対応（`3j`, `2x`, `3dd`, `3gg` など）
- operator-pending count（最小）: `d2w`, `3dw`, `y2w`, `c2w` など `w/b` 系に対応
- `Ctrl-d`, `Ctrl-u`, `Ctrl-f`, `Ctrl-b`（最小ページ移動）
- `Ctrl-e`, `Ctrl-y`（最小スクロール。`wrap` 時はカーソル移動フォールバック）
- `:set number` / `:set relativenumber`（最小）
- `:set nu`, `:set rnu`, `:set ic`, `:set scs`, `:set hls`, `:set ts=`, `:set ft=`（最小 short names）
- `:set all`（最小: 現在値の簡易表示）
- `:set ignorecase` / `smartcase` / `hlsearch`（最小。検索挙動/状態のみ）
- `:set tabstop=4`（最小。buffer-local、Insert `Tab` に反映）
- `:set filetype=rust`（最小。拡張子ベース簡易判定 + 手動上書き）
- `:s/foo/bar/`, `:%s/foo/bar/g`, `:1,3s/foo/bar/g`, `:.,$s/foo/bar/`（最小, literal 置換）
- `m{a-zA-Z}`, `'mark`, `` `mark ``, `Ctrl-o`, `Ctrl-i`（最小 marks/jumplist）
- register prefix（最小）: `\"a`, `\"A`, `\"_`, `\"0`, `\"1`..`\"9` を `y/d/c/x/p` の一部で利用可
- macro（最小）: `q{reg}`, `@{reg}`, `@@`（named macro + count, 再帰深さ制限あり。named register と部分共有）

制限（現状）:

- split/vsplit の TUI 描画は最小タイル表示（文字幅/装飾はまだ粗い）
- `wrap` は最小実装（表示幅=文字数ベース、全角/結合文字は未考慮）
- quickfix/location list は仮想 buffer 最小実装（`:copen` / `:lopen` は split で開く最小版。専用 window 管理はまだ粗い）
- alternate buffer は最小実装（window 間の独立状態や `:bnext!` 系 bang 挙動は未調整）
- Ex bang 挙動は一部のみ（`b*` 系の切替/削除を中心に最小対応）
- `bdelete` 後は他 tab/window と quickfix/location/jumps/marks の buffer 参照を最小再マップ/削除

## ドキュメント

- `docs/spec.md` - 現状仕様と方針
- `docs/todo.md` - ロードマップ
- `docs/parity.md` - `ruvim` 追従の監査チェックリスト
- `docs/plugin.md` - Rust 拡張の初期方針
