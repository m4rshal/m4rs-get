# m4rs-get

m4rshal 公式パッケージマネージャー（v0.1.0）。Windows x64 / ユーザー単位のインストール。

- [公式カタログ](https://m4rs-get.m4rshal.com/)
- [GitHub Releases](https://github.com/m4rshal/m4rs-get/releases)

## インストール

[最新の安定版](https://github.com/m4rshal/m4rs-get/releases/latest)からSetupを取得し、公開SHA-256と照合して実行。Bootstrapを使う場合はソースを確認してから実行する。

```powershell
.\bootstrap.ps1 -Silent
m4rs-get update
m4rs-get search
m4rs-get install waymark
```

## コマンド

| コマンド | 用途 |
|---|---|
| update | レジストリ更新 |
| search / list / show | 公開パッケージ検索・詳細 |
| install | インストール |
| installed | 管理済み一覧 |
| detect / adopt | OS登録検出・取り込み |
| outdated / upgrade | 更新候補・更新 |
| repair / remove | 修復・削除 |
| doctor / verify | キャッシュ診断・OSとDBの整合性 |
| self-update | 本体更新 |

変更操作は必要に応じて --silent / --dry-run を利用。self-update --check は確認のみ、--download-only は取得のみ、--prerelease は開発版を含める。自動更新の終了コードは引き継ぎ結果であり、完了は別プロセスのメッセージとバージョンで確認する。

## 開発

Rust stable (edition 2024)、Windows PowerShell 5.1。cargo test --locked と ./build-setup.ps1。タグ v<version> で公式SetupとSHA-256を公開する。

## 制約

- 公式配布元限定、HTTPS、SHA-256照合。独立したレジストリ署名・リプレイ防止・Authenticodeは未実装。
- 実行を伴うパッケージ操作はネット接続必須。verifyは導入ファイルの完全性検証ではない。
- RCへの自動更新は実機検証済み。完全なロールバック・電源断復旧は未対応。
- 本体アンインストールでは管理DB・キャッシュ・永続Setup・管理パッケージを保持する。
- 対応ライフサイクルはsetup-cli-v1。Waymark・debcliを初期登録。
