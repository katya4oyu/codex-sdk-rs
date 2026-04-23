# codex-sdk-rs Roadmap

## M1: Spawn backend MVP

- `stdio` transport のみで `codex app-server` を起動
- `Codex`, `Thread`, `TurnHandle`, `RunResult` を公開
- `thread/start`, `thread/resume`, `turn/start`, `turn/steer`, `turn/interrupt`
- default approval handler
- mock/fake transport ベースの主要テスト
- `README.md`, `REQUIREMENTS.md`, `ROADMAP.md` を整備

## M1.5: Hardening

- examples の拡充
- error message と stderr tail の整理
- approval policy と unsupported server request の明文化
- test coverage の追加
- CI の安定化

## M2: In-process backend (experimental)

- `inprocess` feature を追加
- `codex-app-server-client` / `codex-app-server` 依存を feature 配下に隔離
- 同一高レベル API で backend 差し替え
- Spawn backend と主要 integration scenario を共有
- experimental 扱いで README に制約を明記

## M3: Backend abstraction stabilization

- `CodexBackend` 抽象化を安定化
- Spawn / In-process の型差分を最小化
- API と examples の収束
- 配布戦略の整理

## In-process acceptance criteria

- 同一高レベル API で backend を差し替えられる
- `inprocess` feature 無効時に重い依存が有効化されない
- Spawn backend の主要 integration scenario を再利用できる
