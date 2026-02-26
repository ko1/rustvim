# rustvim TODO / ロードマップ

`../ruvim/docs/todo.md` を参照しつつ、Rust 版は段階的に進める。

## `ruvim` 追従の優先計画（2026-02-26 再精査）

- [ ] P1: 編集コアの体感差を埋める
  - [x] `.` repeat（最小: `x`, `dd`, `d{motion}` の一部, `p/P`, `r<char>`）
  - [x] `f/F/t/T`, `;`, `,`, `%`（最小）
  - [x] `g*`, `g#`（最小。現状の `*`/`#` と同じ文字列検索ベース）
  - [x] `Ctrl-e`, `Ctrl-y`（最小。`wrap` 時はカーソル移動フォールバック）
  - [x] alias/便利キーの一部（`D C Y s S J ~ gt gT`）最小
  - [x] 画面系キーの一部（`H M L`, `zz/zt/zb`, `ZZ/ZQ`）最小
- [ ] P2: operator/text object を増やす
  - [x] `dj`, `dk`（最小。prefix count `2dj` などの一部対応）
  - [~] operator-pending count の拡張（`d3w`, `3dw` など）
    - [x] `w/b` 系の最小対応（`d2w`, `3dw`, `y2w`, `c2w` など）
    - [ ] 他 motion / text object へ横展開
  - [~] text object を `d/y/c/visual` に接続
    - [x] `iw/aw`
    - [x] quote/bracket（`i\"/a\"`, ``i`/a` ``, `i)/a)`, `i]/a]`, `i}/a}`）最小
    - [x] paragraph（`ip/ap`）最小
  - [ ] Visual block（`Ctrl-v`）最小
- [ ] P3: register / macro
  - [~] register prefix（`\"a`, `\"A`, `\"_`, `\"0`, `\"1-9` の基礎）
    - [x] 読み書きの土台（unnamed/named/`0`/`1-9`/black-hole）
    - [x] `y/d/c/x/p` の一部に接続
    - [x] `:registers` / `:reg` の最小可視化（デバッグ用一覧）
    - [ ] すべての delete/change 系へ接続（未対応の分岐を解消）
    - [ ] system clipboard (`\"+`, `\"*`) backend
  - [~] macro 記録・再生（`q{reg}`, `@{reg}`, `@@`）
    - [x] named macro の最小実装 + count
    - [x] `@@`（直前 macro 再生）
    - [~] register 内容との共有（Vim/RuVim 寄せ）
      - [x] 記録 macro を named register に反映
      - [x] `@{reg}` の named register fallback（最小）
      - [ ] register/macro の完全同一表現化
    - [ ] macro 記録中の細かい互換挙動の調整
- [ ] P4: Ex / command-line 強化
  - [~] `:s` / `:%s` 最小（literal 置換）
    - [x] `:%s/.../.../g`
    - [x] `:s/.../.../`, `:{range}s/.../.../[g]`（range 最小: `.`, `$`, `N`, `%`, `a,b`）
    - [ ] flags / range の拡張（Vim 互換の残り）
  - [x] command-line 履歴（Up=直近, Down=clear の最小）
  - [x] `:noh` / `:nohlsearch`（最小）
  - [x] `:tabfirst` / `:tablast` / `:tabrewind`（最小）
  - [x] `:tabnext {N}` / `:tabprev {N}`（最小）
  - [x] `:tabs` / `:tabonly` / `:tabmove` / `:tabclose {N}`（最小）
    - [x] `[Tabs]` buffer で `Enter` ジャンプ（最小）
    - [x] `:tabmove +/-N`（最小）
    - [x] `:tabmove 0`（最小）
  - [x] `:only`, `:qa[!]`, `:wa`, `:wqa`, `:x` 系 alias（最小）
  - [x] `:wincmd {char}`（最小）
  - [x] `:command`（最小: user Ex command の登録/一覧/実行）
  - [x] `:!`（最小 shell 実行）
  - [x] `:bnext!` / `:bprev!` / `:buffer!` / `:bdelete!`（最小 abandon guard）
  - [~] Ex 補完（Tab）
    - [x] コマンド名 + `:set*` option 名の先頭一致補完（最小）
    - [ ] 文脈補完（引数/option など）
- [ ] P5: option / UI
  - [~] `ignorecase`, `smartcase`, `hlsearch`, `tabstop`, `filetype`（最小）
    - [x] `ignorecase`, `smartcase`, `hlsearch`（検索挙動/状態）
    - [x] `tabstop`（buffer-local / Insert `Tab` に反映）
    - [x] `filetype`（拡張子ベース簡易判定 + `:set filetype=`）
    - [x] short names の一部（`nu`, `rnu`, `ic`, `scs`, `hls`, `ts=`, `ft=`）
  - [ ] SIGWINCH 追従
  - [~] quickfix/location を専用 window として開く（`copen`/`lopen`）
    - [x] `copen/lopen` が最小 split で list buffer を開く（再利用あり）
    - [x] `cclose/lclose` が list window を閉じる（最小）
    - [ ] 専用 window のサイズ/位置/固定挙動
    - [ ] 複数 tab/window と location list のスコープ整合
  - [~] alternate buffer（`#`）の互換性
    - [x] `:buffer #`, `:bdelete #`, `:e #`, `Ctrl-^` / `Ctrl-6` の最小
    - [~] bang 付き buffer command との整合（`bnext!` など）
      - [x] `bnext!` / `bprev!` / `buffer!` / `bdelete!` の最小
      - [x] `bdelete` 後の他 tab/window + qf/loc/jumps/marks 参照更新（最小）
      - [ ] `b*` 系のより厳密な Vim/RuVim 挙動（window/tab/hidden 相当）
    - [ ] window ごとの alternate 挙動の整理（現状は editor 全体で1つ）

## Parity Audit（`ruvim` docs 基準）

`docs/todo.md` は実装優先の TODO なので、`ruvim` 追従の網羅漏れを防ぐために別視点で監査する。

- 監査対象（基準）
  - `../ruvim/docs/binding.md`
  - `../ruvim/docs/command.md`
  - `../ruvim/docs/spec.md`
  - `../ruvim/docs/config.md`
  - `../ruvim/docs/vim_diff.md`
- ステータス基準
  - `[x]` 主要項目が概ね追従済み（最小差分は残ってよい）
  - `[~]` 主要項目は入っているが、精度/入口/周辺が不足
  - `[ ]` 未着手または TODO に明示不足
- スコープメモ
  - Ruby 固有（`ConfigDSL`, `:ruby/:rb` など）は Rust 版では直接追従対象にしない
  - ただし「代替方針（Rust plugin / script bridge）」の TODO は残す

- [~] `binding.md`（キーバインド/モード）
  - [x] Normal/Insert/Visual/Command-line の最小骨格
  - [x] 主要移動/編集/検索/repeat の最小実装（かなり前進）
  - [~] count/operator/text object の横展開（未対応分岐が残る）
  - [ ] Visual block（`Ctrl-v`）
  - [~] command-line mode の細部（履歴/補完は最小、prefix 別挙動の精度は未整理）

- [~] `command.md`（Ex / builtin / UI entry）
  - [x] 日常系 Ex（write/quit/edit/buffer/split/tab/qf/loc/set/noh/help/commands）の最小
  - [x] `:wincmd {char}`（最小）
  - [~] `:s` / `:%s` は literal 置換の最小（range は `.`, `$`, `N`, `%`, `a,b`; flags は `g` のみ）
  - [x] `:command`（Ex command 定義の最小）
  - [x] `:!`（shell 実行の最小実装。status に exit/output 要約）
  - [~] `:grep` / `:make` / `:cfile` / `:lgrep` 系（`vim_diff` 側の実用差分）
    - [x] `:grep` / `:lgrep` の最小 alias（`vimgrep` / `lvimgrep` 相当）
    - [x] `:make` / `:cfile` の placeholder（受理 + 明示メッセージ）
    - [ ] `:make` / `:cfile` の quickfix 連携
  - [ ] `:ruby` / `:rb`（Rust 版では直接移植しない。代替拡張機構で扱う）

  - [~] `spec.md`（全体仕様）
  - [x] `Buffer` / `Window` / `Editor` の分離
  - [x] split/tab の最小 state と TUI 描画
  - [x] Undo/Redo, registers, marks/jumps, macros の基礎（最小）
  - [~] コマンドモデル/registry 分離（概念はあるが実装は一体化気味）
  - [~] CLI 起動オプション互換（`-u/--clean/-d/-q/-S` 等の整理）
    - [x] `--clean`, `-u {path|NONE}` の最小実装（init 制御）
    - [x] `-S`, `-q`, `-d` の placeholder 受理 + 未実装通知
    - [ ] 起動動作の実実装（session/qf/diff）
  - [ ] Keymap layering
  - [ ] リサイズ対応（SIGWINCH）
  - [ ] 文字幅/grapheme/全角/結合文字の精度
  - [ ] encoding 方針の実装（UTF-8 前提からの拡張）
  - [~] 設定ファイル（init 読み込み）
    - [x] `~/.config/rustvim/init.ex` の最小（Ex 行ベース）
    - [ ] 設定 DSL / richer config
  - [ ] syntax highlight（最小）
  - [~] テストは増えているが、描画/CLI の統合テストは未整備

  - [~] `config.md`（設定/UI 設定）
  - [x] `:set` / `:setlocal` / `:setglobal` の入口（最小）
  - [~] option の最小実装（`wrap/number/relativenumber/ignorecase/smartcase/hlsearch/tabstop/filetype`）
  - [x] option の短縮名の一部（`nu`, `rnu`, `ic`, `scs`, `hls`, `ts`, `ft`）
  - [~] `:set` 高度構文（`+=`, `-=`, `^=`, `&`, `<`, `:set all` など）
    - [x] `:set all` の最小（簡易表示）
    - [ ] `:set` 高度構文（`+=`, `-=`, `^=`, `&`, `<` など）
  - [~] 設定ファイルロード/永続設定
    - [x] init ファイル最小（Ex 行ベース）
    - [ ] 永続設定 / richer config
  - [ ] Ruby `ConfigDSL` 互換（Rust 版では直接移植しない）

- [~] `vim_diff.md`（差分の埋め込み）
  - [x] 日常編集で効く差分の多くは最小実装済み（buffer/split/tab/qf/loc/search/repeat/register/macro）
  - [~] 差分の「精度詰め」項目（scroll, repeat 粒度, text object/register 詳細）
  - [~] CLI 差分（起動オプション）
    - [~] `--clean`, `-u`（最小実装）
    - [x] `-S`, `-q`, `-d` placeholder 受理
    - [ ] 実動作の互換（session/qf/diff）
  - [ ] option 差分（短縮名/高度構文）
  - [ ] 画面/端末差分（resize/描画精度/文字幅）
  - [ ] 永続化差分（undofile/session 等、長期）

### Parity Audit から追加したい TODO（未整理分）

- [x] CLI 互換の監査項目を TODO 化（`ruvim/docs/spec.md` / `command.md` の起動オプション節）
- [x] `:!` の最小実装（placeholder 脱却）
- [x] `:command` の最小実装（登録/一覧/実行の最小）
- [~] `:s` / `:%s` の range / flags 拡張 TODO（range 最小は実装済み、flags など残り）
- [x] 設定ファイル (`init`) ロードの最小実装 TODO を追加（Ruby DSL 互換は別）
- [ ] 文字幅/encoding の精度 TODO を `P5` へ昇格（実用差が大きい）
- [x] `vim_diff.md` の差分項目を「Rust 側 parity checklist」に転記する専用 doc（`docs/parity.md` 雛形）

## Phase 0: 編集コアの土台（進行中）

- [x] Cargo プロジェクト初期化
- [x] `Buffer` / `Window` / `Editor` 分離
- [x] 最小 mode（Normal / Insert / Command-line）
- [x] 最小 Ex（`:w`, `:q`, `:e`, `:help`）
- [x] line-based REPL で手動検証できる形にする
- [x] 単語移動 `w b e`（簡易）
- [x] `c`（最小: `cc`, `ch`, `cl`, `c$`）
- [x] `y` / `p`（最小: `yy`, `p`, `P`）
- [x] 検索 `/ ? n N`（最小, 文字列検索）
- [x] Undo/Redo（最小, 1キー単位）
- [x] `.` repeat（最小: `x`, `dd`, `d{motion}` の一部, `p/P`, `r<char>`）

## Phase 1: raw mode TUI（継続）

- [x] raw mode 入力（`stty` ベース）
- [x] ANSI 再描画ループ
- [x] ステータスライン / コマンドライン表示（最小）
- [x] スクロール（単一 window, 最小）
- [ ] 画面サイズ追従（SIGWINCH）
- [ ] Windows/macOS 含む raw mode 抽象化（現状 `stty` 依存）

## Phase 2: Vim らしさを増やす

- [ ] operator-pending（`d{motion}`, `c{motion}`, `y{motion}`）
  - 現状一部: `dd`, `dh`, `dl`, `d$`, `dw`, `db`, `dj`, `dk`, `cc`, `ch`, `cl`, `c$`, `cw`, `cb`, `yy`, `yw`, `yb`
- [x] Visual mode（char/line, 最小）
  - 現状: `v`, `V`, 移動, `y`, `d`
  - 制限: charwise は単一行中心
- [~] register 最小実装
  - 現状最小: unnamed / named / `0` / `1-9` / `"_` の基礎、`:registers`, macro の一部共有
  - 残り: `y/d/c/x/p` 全分岐への接続整理、clipboard backend
- [x] mark / jump list 最小実装
- [x] count 対応（最小: `3j`, `2x`, `5dd`, `3gg` など）
  - [~] count を operator-pending 全体へ拡張（`d3w`, `3dw`, `2cw` 等）
    - [x] `w/b` 系の最小対応
    - [ ] 行移動/text object/Visual などの組み合わせ整理

## Phase 3: Ex/バッファ管理

- [x] `:buffers`, `:ls`（最小, `[Buffers]` 仮想 buffer + `Enter` ジャンプ）
- [x] `:bnext`, `:bprev`, `:buffer`, `:bdelete`（最小, split/tab/alternate/bang の一部対応）
- [x] quickfix 最小（`:vimgrep`, `:copen`, `:cnext`, `:cprev`）
  - 一覧仮想 buffer（`[Quickfix List]`）と `Enter` ジャンプを追加
- [x] location list 最小（`:lvimgrep`, `:lopen`, `:lnext` など）
  - 一覧仮想 buffer（`[Location List]`）と `Enter` ジャンプを追加
- [ ] 複数 buffer 表示の前提整理
- [x] help バッファ（仮想 buffer）

## Phase 4: split/tab（`ruvim` 追従）

- [x] `:split`, `:vsplit`（最小 state）
- [x] `Ctrl-w` window 操作（最小: `w/h/j/k/l/p/t/b`、`s/v`、`o/T`、`=`）
- [x] `:tabnew`, `:tabnext`, `:tabprev`（最小 state）
- [x] layout data structure（最小: `single/horizontal/vertical` + tab snapshot）
- [x] 複数ペイン描画（horizontal / vertical tile, 最小）
- [~] window サイズ調整 / equalize / close-others 等
  - [x] close-others（`:only`, `Ctrl-w o`）
  - [x] equalize 受理（`Ctrl-w =`, 最小 no-op）
  - [ ] 実サイズ変更（resize, balance 実処理）

## Phase 5: 設定 / 拡張

- [ ] option system（`set`, `setlocal`, `setglobal`）
  - 現状最小: `wrap`, `number`, `relativenumber`, `ignorecase`, `smartcase`, `hlsearch`, `tabstop`, `filetype`
- [ ] keymap registry + layering
- [ ] internal command registry / ex registry 分離
- [ ] Rust plugin trait の安定化
- [~] 再コンパイル不要の拡張手段（script bridge / RPC）検討
  - [x] 方針整理（`cargo` 前提 / バイナリ配布後回し / DSL 後回し）
  - [ ] `stdio/RPC` 最小プロトコル設計
  - [ ] `stdio/RPC` 最小ホスト実装

## 品質

- [ ] ユニットテスト拡充（buffer, motions, ex）
- [ ] スナップショットテスト（描画）
- [ ] CLI 統合テスト
- [ ] ベンチ（大きいファイル編集）
