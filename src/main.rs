mod self_update;
mod security;
mod lifecycle;
mod install;
use anyhow::{Context, Result, bail, ensure};
use clap::{Parser, Subcommand};
use directories::ProjectDirs;
use serde::Deserialize;
use std::{collections::BTreeMap, fs, io::{Read, Write}, path::{Path, PathBuf}, time::Duration};

const URL: &str = "https://m4rs-get.m4rshal.com/index.json";
const MAX_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Parser)]
#[command(version, about = "m4rs-get 公式パッケージマネージャー")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// レジストリ情報を更新
    Update,
    /// パッケージを検索
    Search { query: Option<String> },
    /// 公開パッケージ一覧
    List,
    /// パッケージ詳細
    Show { id: String },
    /// ローカル環境を診断
    Doctor,
    /// インストーラーを検証して実行
    Install { id: String, #[arg(long)] version: Option<String>, #[arg(long)] dry_run: bool, #[arg(long)] silent: bool },
    /// m4rs-get が登録したパッケージ一覧
    Installed,
    /// 更新可能な管理パッケージ
    Outdated,
    /// 管理パッケージを更新
    Upgrade { id: Option<String>, #[arg(long, conflicts_with = "id", required_unless_present = "id")] all: bool, #[arg(long)] dry_run: bool, #[arg(long)] silent: bool },
    /// 管理パッケージを削除
    Remove { id: String, #[arg(long)] dry_run: bool, #[arg(long)] silent: bool },
    /// 管理パッケージを修復
    Repair { id: String, #[arg(long)] dry_run: bool, #[arg(long)] silent: bool },
    /// OSの登録情報から既存導入を取り込む
    Adopt { id: String },
    /// OSの登録情報を確認
    Detect { id: String },
    /// 管理DBとOS登録の整合性を検証
    Verify,
    /// 本体の更新を確認し、検証済みSetupを取得
    SelfUpdate { #[arg(long)] prerelease: bool, #[arg(long)] check: bool, #[arg(long, conflicts_with = "check")] download_only: bool },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Registry {
    schema_version: u32,
    id: String,
    name: String,
    packages: BTreeMap<String, Package>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Package {
    versions: BTreeMap<String, Release>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Release {
    name: String,
    version: String,
    platforms: BTreeMap<String, Platform>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Platform {
    installer: Asset,
    update: Option<Asset>,
    lifecycle: Option<Lifecycle>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lifecycle {
    product_key: String,
    owner_value: String,
    owner: String,
    strategy: String,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Asset {
    #[serde(rename = "type")]
    kind: String,
    url: String,
    sha256: String,
}

fn parse(bytes: &[u8]) -> Result<Registry> {
    ensure!(bytes.len() as u64 <= MAX_BYTES, "レジストリが大きすぎます");
    security::reject_duplicates(bytes)?;
    let r: Registry = serde_json::from_slice(bytes).context("JSON解析失敗")?;
    ensure!(r.schema_version == 1 && r.id == "com.m4rshal.get", "非対応のレジストリ");
    ensure!(!r.name.trim().is_empty(), "レジストリ名が空です");
    for (id, p) in &r.packages {
        ensure!(!id.is_empty() && id.as_bytes()[0].is_ascii_alphanumeric() && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'), "不正なID: {id}");
        ensure!(!p.versions.is_empty(), "バージョンがありません: {id}");
        for (v, release) in &p.versions {
            ensure!(v == &release.version && semver::Version::parse(v).is_ok(), "不正なバージョン: {v}");
            ensure!(!release.name.trim().is_empty() && !release.platforms.is_empty(), "不正なリリース: {id}");
            for (platform_name, platform) in &release.platforms {
                ensure!(platform_name.len() <= 64 && !platform_name.is_empty() && platform_name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'), "不正なプラットフォーム");
                if platform.lifecycle.is_some() { ensure!(platform.installer.kind == "exe", "setup-cli-v1 は EXE が必要です"); }
                if let Some(l) = &platform.lifecycle { lifecycle::validate(l)?; }
                for a in std::iter::once(&platform.installer).chain(platform.update.iter()) {
                    security::asset_url(&a.url)?;
                    ensure!(matches!(a.kind.as_str(), "exe" | "msi" | "zip" | "tar.gz"), "未対応の形式");
                    ensure!(a.sha256.len() == 64 && a.sha256.bytes().all(|b| b.is_ascii_hexdigit()), "不正なSHA-256");
                }
            }
        }
    }
    Ok(r)
}

fn cache_path() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("com", "m4rshal", "m4rs-get").context("キャッシュディレクトリを取得できません")?;
    Ok(dirs.cache_dir().join("index.json"))
}
fn load(path: &Path) -> Result<Registry> {
    let mut bytes = Vec::new();
    fs::File::open(path).context("キャッシュがありません。m4rs-get update を実行してください")?
        .take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    parse(&bytes)
}
fn update(path: &Path) -> Result<()> {
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let response = client.get(URL).send()?.error_for_status()?;
    ensure!(response.status().is_success(), "レジストリ取得失敗");
    let mut bytes = Vec::new();
    response.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    let r = parse(&bytes)?;
    let dir = path.parent().context("キャッシュパス不正")?;
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(&bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).context("キャッシュ保存失敗")?;
    println!("更新完了: {} ({} パッケージ)", r.name, r.packages.len());
    Ok(())
}
fn latest(p: &Package) -> Option<&Release> {
    p.versions.values().max_by_key(|r| semver::Version::parse(&r.version).ok())
}
fn search(r: &Registry, query: &str) {
    let q = query.to_lowercase();
    let mut count = 0;
    for (id, p) in &r.packages {
        if let Some(v) = latest(p) {
            if id.contains(&q) || v.name.to_lowercase().contains(&q) {
                println!("{id}\t{}\t{}", v.version, v.name);
                count += 1;
            }
        }
    }
    if count == 0 { println!("該当するパッケージはありません。"); }
}
fn run() -> Result<()> {
    let cli = Cli::parse();
    let path = cache_path()?;
    match cli.command {
        Command::Update => update(&path)?,
        Command::SelfUpdate { prerelease, check, download_only } => self_update::run(prerelease, check, download_only)?,
        Command::Verify => lifecycle::verify(&load(&path)?)?,
        Command::Install { id, version, dry_run, silent } => { if !dry_run { update(&path)?; } install::run(&load(&path)?, &id, version.as_deref(), dry_run, silent)?; },
        Command::Outdated => lifecycle::outdated(&load(&path)?)?,
        Command::Upgrade { id, all, dry_run, silent } => { if !dry_run { update(&path)?; } lifecycle::upgrade(&load(&path)?, id.as_deref(), all, dry_run, silent)?; },
        Command::Remove { id, dry_run, silent } => { if !dry_run { update(&path)?; } lifecycle::change(&load(&path)?, &id, "uninstall", dry_run, silent)?; },
        Command::Repair { id, dry_run, silent } => { if !dry_run { update(&path)?; } lifecycle::change(&load(&path)?, &id, "repair", dry_run, silent)?; },
        Command::Adopt { id } => { update(&path)?; lifecycle::adopt(&load(&path)?, &id)?; },
        Command::Detect { id } => lifecycle::detect(&load(&path)?, &id)?,
        Command::Installed => install::list()?,
        Command::Search { query } => search(&load(&path)?, &query.unwrap_or_default()),
        Command::List => search(&load(&path)?, ""),
        Command::Show { id } => {
            let r = load(&path)?;
            let p = r.packages.get(&id).with_context(|| format!("パッケージがありません: {id}"))?;
            let v = latest(p).context("バージョンがありません")?;
            println!("ID: {id}\nName: {}\nVersion: {}", v.name, v.version);
            for platform in v.platforms.keys() { println!("Platform: {platform}"); }
        }
        Command::Doctor => {
            println!("Registry: {URL}\nOS: {}\nArch: {}\nCache: {}", std::env::consts::OS, std::env::consts::ARCH, path.display());
            match load(&path) {
                Ok(r) => println!("Cache: OK ({} packages)", r.packages.len()),
                Err(e) => bail!("Cache: {e:#}"),
            }
        }
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("エラー: {e:#}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const EMPTY: &[u8] = br#"{"schemaVersion":1,"id":"com.m4rshal.get","name":"Official","packages":{}}"#;
    #[test]
    fn empty_registry() { assert!(parse(EMPTY).unwrap().packages.is_empty()); }
    #[test]
    fn wrong_identity() { assert!(parse(br#"{"schemaVersion":1,"id":"other","name":"Official","packages":{}}"#).is_err()); }
    #[test]
    fn wrong_schema() { assert!(parse(br#"{"schemaVersion":2,"id":"com.m4rshal.get","name":"Official","packages":{}}"#).is_err()); }
    #[test]
    fn malformed() { assert!(parse(b"{").is_err()); }
    #[test]
    fn cache_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("index.json");
        fs::write(&path, EMPTY).unwrap();
        assert!(load(&path).is_ok());
    }
}
