# codex-sdk-rs Requirements

## Goal

別 Rust プロジェクトから Codex を SDK 的に扱えることを目的に、まず Spawn 版の高レベル async API を提供する。

M1 の成功条件:

- `Codex::spawn(...)` で `codex app-server` を起動できる
- `Codex` / `Thread` / `TurnHandle` の高レベル API で 1 turn を完結できる
- `thread/start`, `thread/resume`, `turn/start`, `turn/steer`, `turn/interrupt` を呼べる
- `RunResult` で `final_response`, `items`, `usage` を取得できる
- server-side approval request を SDK が自動応答できる
- `codex` 実バイナリなしでも mock/fake transport ベースで主要テストが回る

## Non-goals for M1

- in-process backend の実装
- websocket transport の正式サポート
- sync API
- 同時複数 turn streaming
- 低レベル JSON-RPC client の安定公開

## Public API

公開 API は Tokio async の高レベル API に固定する。

- `Codex::spawn(config) -> Result<Codex>`
- `Codex::start_thread(options) -> Result<Thread>`
- `Codex::resume_thread(thread_id) -> Result<Thread>`
- `Thread::run(input, options) -> Result<RunResult>`
- `Thread::turn(input, options) -> Result<TurnHandle>`
- `TurnHandle::stream() -> impl Stream<Item = Result<Notification>>`
- `TurnHandle::run() -> Result<TurnCompleted>`
- `TurnHandle::steer(...)`
- `TurnHandle::interrupt(...)`

## Constraints

- v1 transport は `stdio` のみ
- protocol 型は `codex-app-server-protocol` を利用する
- SDK 独自 error 型で transport / JSON-RPC / protocol / process exit / turn failure を分離する
- approval request は default accept handler を持つ
- active turn consumer は 1 つまでとし、2 つ目は明確な error を返す

## In-process backend policy

- `codex-app-server` / `codex-app-server-client` / `codex-core` 依存を伴う重い構成なので M1 では未実装
- 外部利用向けの安定 API ではなく、M2 以降の `experimental` 扱いとする
- feature flag は `inprocess`、デフォルト無効にする
- backend 切り替えは将来的に `CodexBackend::{Spawn, InProcess}` ベースで扱う
- 設計対象は別 API ではなく、同じ高レベル API の backend 差し替えとする

## Acceptance tests

- initialize handshake 成功
- `thread/start -> turn/start -> item/completed -> turn/completed`
- approval handler が command/file change approval を accept
- JSON-RPC error の伝播
- 子プロセス EOF / 早期終了時の error 整形
- 単一 turn stream 制約の確認
