# rustvim 拡張メモ（Rust 版）

Ruby 版の `init.rb` DSL は、そのまま移植しません。

## 方針（採用）

- 当面は `cargo` があることを前提にする
- バイナリ配布は後回し（仕様/拡張APIが固まってから）
- DSL は後回し（少なくとも優先度を下げる）
- 拡張は `init.ex` / `:command` + 将来の `stdio/RPC` に寄せる

理由（要約）:

- DSL は構文/パーサ/実行器/エラー表示/互換性の負債で重い
- 仕様が固まる前に DSL を作ると固定化コストが高い
- `cargo` 前提なら Rust での拡張開発を先に進めやすい
- 分岐や複雑なロジックは将来の外部プロセス拡張に逃がせる

## 現時点の考え方

ユーザー要望:

- Rust で拡張を書けるとうれしい
- ただし毎回コンパイルは面倒

このトレードオフに対して、Rust 版は段階的に解決します。

補足（現状実装）:

- `src/plugin.rs` に `Plugin` trait の雛形あり
- まだ起動時ローダーや ABI は未実装
- `~/.config/rustvim/init.ex` と `:command` による最小の拡張入口はある（alias/設定中心）

## 段階案

### 0. `init.ex` + `:command`（現状）

- 設定・alias・ショートカット用途
- 再コンパイル不要
- Ex 行ベースで起動時ロード可能（`--clean`, `-u {path|NONE}` で制御）
- 条件分岐/ループ/変数はない（DSL ではない）

想定用途:

- `set nu rnu`
- `command QF copen`
- `command LG lgrep /TODO/`

### 1. 静的 plugin（最初の本格段階）

- `Plugin` trait を実装
- 起動時に `CommandRegistry` へ登録
- 型安全、実装しやすい
- デメリット: 再コンパイルが必要
- ただし当面は `cargo` 前提なので許容する

現状の雛形:

- `src/plugin.rs`
- `src/commands.rs`

### 2. 外部プロセス拡張（有力）

- エディタ本体とは別プロセスで拡張を動かす
- `stdio` / socket で通信
- コンパイル不要な言語（Ruby, Lua, Python 等）も使える
- 落ちても本体を巻き込みにくい

まずは Ex / 内部コマンドの抽象化を先に固めてから着手する。

最初に狙う最小機能（案）:

- `rpc.exec_ex {"cmd":"buffers"}`
- `rpc.feed_keys {"keys":"ggdd"}`
- `rpc.get_state {"what":"cursor|buffer|status"}`
- 応答形式は JSON Lines（`stdio`）

### 3. WASM / dynamic loading（後回し）

- 配布性やサンドボックスの利点はある
- ただし ABI/ホスト関数設計が先に必要

## 実装ポリシー

- まず編集コアとコマンドモデルを先に安定化
- 拡張 API は「壊してよい実験 API」から開始
- `docs/spec.md` に現状 API を随時記録
- `docs/todo.md` / `docs/parity.md` で Ruby DSL 互換は直接追わず、代替拡張路線を追跡する
