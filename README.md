# m4rs-get

m4rshal 公式パッケージマネージャー。開発中（Phase 3）。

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

list は現段階では公開パッケージ一覧。doctor はローカルキャッシュを検証する（ネットワーク診断は未実装）。初回インストーラー（Windows EXE/MSI）、SHA-256検証、SQLite登録を実装。installed は m4rs-get 経由の登録一覧であり、OS上の実インストール状態や既存導入は未検出。終了コード0のみ登録。マニフェスト対応パッケージの更新・削除・修復・OS登録検出・取り込みに対応。レジストリ署名は未確定。公的コード署名は使用しない。

## インストール検証

`cargo run -- install waymark --dry-run` で候補確認。`cargo run -- install waymark` は実際にインストーラーを起動します。既存導入のない検証環境で実施してください。`cargo run -- installed` で登録確認。

## ライフサイクル（setup-cli-v1）

`detect waymark` / `adopt waymark` / `outdated` / `upgrade waymark` / `upgrade --all` / `repair waymark` / `remove waymark`。変更操作には `--dry-run` と `--silent` を指定可能。各 Setup の公式サブコマンドを使用し、OS製品登録を照合する。既存のブックマークはSetupの仕様に従い保持される。直接ファイル置換・ロールバックは未実装。OS登録はファイル実体の完全性を保証しない。

マニフェストの lifecycle で製品キー・所有者・操作方式を定義。Waymark と debcli が初期対応。旧クライアントは新しいレジストリ項目に非対応のため alpha.4 へ更新すること。

## セキュリティ（alpha.5）

実行を伴う操作は公式HTTPSレジストリを再取得し、取得失敗時は古いキャッシュで実行しない。配布元は m4rshal の GitHub Releases、リダイレクト先は GitHub の配布ホストに制限。重複JSONキーを拒否し、保存後のファイルもSHA-256を再照合。`verify` は管理DBとOS製品登録の整合性検証であり、導入ファイルの完全性検査ではない。独立したレジストリ署名、リプレイ防止、Authenticode は未実装。ネットワークなしの変更操作は非対応。

## 本体 Setup (alpha.6)

Windows x64、Rust stable、PowerShell 5.1 で `./build-setup.ps1` を実行。dist に Setup EXE と SHA-256 を生成。ユーザー単位で `%LOCALAPPDATA%/Programs/m4rs-get/bin` に配置し、User PATH と HKCU 製品登録を更新。Setup の install/update/repair/uninstall/status と --silent に対応。CLI終了後にSetupを実行する。アンインストールは管理DB・キャッシュと永続Setupを保持する。自動self-update、公開リリース、署名、登録変更の完全なロールバックは未実装。実機検証前はテストユーザーで使用すること。

## 配布・本体更新 (alpha.7)

タグ `v<version>` のpushでWindows Setupをビルドし、GitHub ReleasesにEXEとSHA-256を公開する。alpha版はprerelease。`bootstrap.ps1` は既定で安定版、`-Prerelease` または `-Version` で別チャネルを選択する。`m4rs-get self-update --check --prerelease` は更新候補確認、`m4rs-get self-update --prerelease` はSHA-256検証済みSetupの取得まで行う。CLI終了後に表示されたSetupを `update` で手動実行する。自動置換は未対応。GitHub APIのasset digestを必須とする。公開CA署名なし。

## alpha.8 統合検証

同一バージョンで異なるSetupバイナリは別名で永続配置する。既存Setupを上書きしない。Bootstrapの `-DownloadOnly -OutputDirectory <dir>` で実行せず検証済みSetupを取得可能。self-update は適用コマンドを表示する（手動適用）。alpha.7 から公開版 alpha.8 を取得して検証する。

## alpha.9 自動更新

Setup導入済みのCLIで `self-update --prerelease` を実行すると、検証済みSetupを独立したPowerShellプロセスに引き継ぐ。親CLIの終了をプロセスハンドルで待機し、SHA-256を再照合後にSetupを実行、更新後のバージョンを確認する。成功時に一時ファイルを削除。失敗時はSetupを保持する。CLIの終了コードは引き継ぎの成否であり、更新結果そのものではない。完了メッセージを確認すること。`--download-only` は従来の手動適用用。alpha.9から次の公開版への更新で実機検証する。
