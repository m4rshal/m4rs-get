# m4rs-get

m4rshal 公式パッケージマネージャー。開発中（Phase 1）。

公式レジストリ: https://m4rs-get.m4rshal.com/index.json

## 開発・検証

Rust stable (edition 2024)。`cargo build`、`cargo test`。

```powershell
cargo run -- update
cargo run -- search
cargo run -- list
cargo run -- show waymark
cargo run -- doctor
```

list は現段階では公開パッケージ一覧。doctor はローカルキャッシュを検証する（ネットワーク診断は未実装）。初回インストーラー、更新、削除、インストール済みDBは未実装。レジストリ署名は未確定。公的コード署名は使用しない。
