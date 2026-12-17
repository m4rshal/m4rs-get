# m4rs-get

m4rshal 公式パッケージマネージャー。開発中（Phase 2）。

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

list は現段階では公開パッケージ一覧。doctor はローカルキャッシュを検証する（ネットワーク診断は未実装）。初回インストーラー（Windows EXE/MSI）、SHA-256検証、SQLite登録を実装。installed は m4rs-get 経由の登録一覧であり、OS上の実インストール状態や既存導入は未検出。終了コード0のみ登録。更新・削除は未実装。レジストリ署名は未確定。公的コード署名は使用しない。

## インストール検証

`cargo run -- install waymark --dry-run` で候補確認。`cargo run -- install waymark` は実際にインストーラーを起動します。既存導入のない検証環境で実施してください。`cargo run -- installed` で登録確認。
