# codex-sdk-rs

Rust SDK for Codex app-server.

この repo の M1 は Spawn 版です。`codex app-server --listen stdio://` を子プロセスで起動し、
JSON-RPC v2 を通じて `Codex` / `Thread` / `TurnHandle` の高レベル API を提供します。

進捗と今後の方針は [ROADMAP.md](./ROADMAP.md)、要件は [REQUIREMENTS.md](./REQUIREMENTS.md) を参照してください。

## Current status

- Spawn backend: v1 実装あり
- In-process backend: まだ未実装
- 正式サポート transport: `stdio` のみ
- 公開 API: Tokio async の高レベル API 中心

## Quickstart

```rust
use codex_sdk_rs::{AppServerConfig, Codex, ThreadOptions, TurnOptions};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let codex = Codex::spawn(AppServerConfig::default()).await?;
    let thread = codex.start_thread(ThreadOptions::default()).await?;
    let result = thread.run("Say hello in one sentence.", TurnOptions::default()).await?;
    println!("{:?}", result.final_response);
    Ok(())
}
```

## Resume an existing thread

```rust
use codex_sdk_rs::{AppServerConfig, Codex};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let codex = Codex::spawn(AppServerConfig::default()).await?;
    let thread = codex.resume_thread("thr_123").await?;
    let turn = thread.turn("Continue from the previous turn", Default::default()).await?;
    let completed = turn.run().await?;
    println!("{}", completed.id);
    Ok(())
}
```

## Design notes

- `Codex::spawn(...)` は `codex app-server` を起動し、`initialize` / `initialized` handshake を内部で完了します
- `Thread::run(...)` は `turn/start` 後に通知を消費して `RunResult` を組み立てます
- approval request は SDK 側で処理し、デフォルトでは command/file change approval を accept します
- 同時複数 turn stream は v1 では非対応です

## Local CI

```bash
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```
