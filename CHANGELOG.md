# Changelog

## 0.1.0 — 2026-12-17

- 初回安定版。Windows x64向け公式パッケージマネージャー。
- 公式レジストリ、検索、導入、更新、修復、削除、既存導入の取り込み、SQLite管理DB。
- Waymark 0.3.0 と debcli 0.1.0 に対応。
- SHA-256検証、Setup、Bootstrap、Self-updateを提供。
- RCへの自動更新、本体修復・削除・再導入、管理DB保持を実機確認済み。
- Bootstrap構文修正とPowerShell CIを含む。独立署名・完全な障害復旧は未対応。

## 0.1.0-rc.1

- RC・Betaのバージョン比較、Setup単体テスト、Bootstrapのバージョン順選択、README整理。

## 0.1.0-alpha.9

- Self-updateの自動適用と再ハッシュ、適用後バージョン確認、成功時の一時ファイル削除を追加。

## 0.1.0-alpha.8

- 同一バージョンの異なるSetupを別名で保持、Bootstrap取得専用モード、更新適用コマンド表示。

## 0.1.0-alpha.7

- Release Workflow、Bootstrap、self-update の確認・取得機能を追加。

## 0.1.0-alpha.6

- Windows用本体SetupとSHA-256生成スクリプトを追加。

## 0.1.0-alpha.5

- 配布元とリダイレクト制限、JSON重複拒否、実行前レジストリ再取得、保存ファイル再ハッシュ、verify を追加。

## 0.1.0-alpha.4

- ライフサイクルをマニフェスト駆動に変更し、debcli 対応を追加。

## 0.1.0-alpha.3

- WaymarkのOS登録検出、取り込み、更新、修復、削除、更新一覧を追加。
- WaymarkとMSIのサイレント初回導入。

## 0.1.0-alpha.2

- インストーラー取得・SHA-256検証・SQLite登録。

## 0.1.0-alpha.1

- CLI・公式レジストリ取得・キャッシュ。

### rc.1 配布スクリプト修正（main）

- Bootstrapの構文破損を修正。Windows PowerShell構文検証と不正バージョン拒否をCI・Releaseに追加。公開済みrc.1のSetupは変更なし。
