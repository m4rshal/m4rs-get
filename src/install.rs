use super::{Asset, Registry, Result, Context, ensure, bail, ProjectDirs, Duration};
use sha2::{Digest, Sha256};
use rusqlite::{Connection, params, TransactionBehavior};
use std::{fs, io::{Read, Write}, path::Path, process::Command};

const MAX_DOWNLOAD: u64 = 1024 * 1024 * 1024;

pub(super) fn database() -> Result<Connection> {
    let dirs = ProjectDirs::from("com", "m4rshal", "m4rs-get").context("管理ディレクトリを取得できません")?;
    fs::create_dir_all(dirs.data_local_dir())?;
    let db = Connection::open(dirs.data_local_dir().join("installed.sqlite3"))?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS installed (id TEXT PRIMARY KEY, version TEXT NOT NULL, platform TEXT NOT NULL);")?;
    Ok(db)
}

pub fn list() -> Result<()> {
    let db = database()?;
    let mut stmt = db.prepare("SELECT id, version, platform FROM installed ORDER BY id")?;
    let mut rows = stmt.query([])?;
    let mut count = 0;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let version: String = row.get(1)?;
        let platform: String = row.get(2)?;
        println!("{id}\t{version}\t{platform}");
        count += 1;
    }
    if count == 0 { println!("管理対象のインストール済みパッケージはありません。"); }
    Ok(())
}

pub(super) fn platform() -> Result<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Ok("windows-x64"),
        ("windows", "aarch64") => Ok("windows-arm64"),
        _ => bail!("この環境のインストールにはまだ対応していません"),
    }
}

pub(super) fn download(asset: &Asset, target: &Path) -> Result<()> {
    super::security::asset_url(&asset.url)?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(600))
        .https_only(true)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 10 || !super::security::redirect_allowed(attempt.url()) { attempt.error("不正なリダイレクト") }
            else { attempt.follow() }
        })).build()?;
    let response = client.get(&asset.url).send()?.error_for_status()?;
    ensure!(response.status().is_success(), "ダウンロード失敗");
    let total = response.content_length();
    ensure!(total.is_none_or(|n| n <= MAX_DOWNLOAD), "配布物が大きすぎます");
    let mut reader = response.take(MAX_DOWNLOAD + 1);
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(target)?;
    let mut hash = Sha256::new();
    let mut buf = [0u8; 65536];
    let mut count = 0u64;
    let mut next = 8 * 1024 * 1024;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 { break; }
        count += n as u64;
        ensure!(count <= MAX_DOWNLOAD, "配布物が大きすぎます");
        hash.update(&buf[..n]);
        file.write_all(&buf[..n])?;
        if count >= next { eprintln!("Downloaded: {} MiB", count / 1024 / 1024); next = count + 8 * 1024 * 1024; }
    }
    ensure!(total.is_none_or(|n| n == count), "ダウンロードサイズ不一致");
    file.sync_all()?;
    drop(file);
    verify_digest(&format!("{:x}", hash.finalize()), &asset.sha256)?;
    let actual = hash_file(target)?;
    verify_digest(&actual, &asset.sha256)?;
    println!("SHA-256: OK ({count} bytes)");
    Ok(())
}

fn hash_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 65536];
    let mut count = 0u64;
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 { break; }
        count += n as u64;
        ensure!(count <= MAX_DOWNLOAD, "配布物が大きすぎます");
        hash.update(&buffer[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}
fn verify_digest(actual: &str, expected: &str) -> Result<()> {
    ensure!(actual.eq_ignore_ascii_case(expected), "SHA-256 不一致。実行を中止しました");
    Ok(())
}

pub fn run(registry: &Registry, id: &str, requested: Option<&str>, dry_run: bool, silent: bool) -> Result<()> {
    let platform = platform()?;
    let pkg = registry.packages.get(id).context("パッケージがありません")?;
    let release = if let Some(v) = requested {
        pkg.versions.get(v).context("指定バージョンがありません")?
    } else {
        pkg.versions.values().filter(|r| r.platforms.contains_key(platform))
            .filter(|r| semver::Version::parse(&r.version).is_ok_and(|v| v.pre.is_empty()))
            .max_by_key(|r| semver::Version::parse(&r.version).ok()).context("対応する安定版がありません")?
    };
    let target = release.platforms.get(platform).context("対応プラットフォームがありません")?;
    let asset = &target.installer;
    let lifecycle = target.lifecycle.as_ref();
    ensure!(matches!(asset.kind.as_str(), "exe" | "msi"), "非対応のインストーラー形式");
    ensure!(!silent || lifecycle.is_some() || asset.kind == "msi", "このパッケージのサイレント導入は未対応です");
    println!("Package: {} {} ({platform})", release.name, release.version);
    println!("Installer: {}", asset.url);
    if dry_run { println!("Dry run: ダウンロード・実行・登録なし"); return Ok(()); }

    let mut db = database()?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let exists: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM installed WHERE id=?1)", [id], |r| r.get(0))?;
    ensure!(!exists, "既に m4rs-get に登録されています。upgrade または repair を使用してください");

    if let Some(l) = lifecycle { ensure!(super::lifecycle::detected(l)?.is_none(), "既に導入されています。adopt を使用してください"); }
    let temp = tempfile::tempdir()?;
    let path = temp.path().join(format!("setup.{}", asset.kind));
    download(asset, &path)?;
    println!("インストーラーを実行します");
    let status = if asset.kind == "msi" {
        let root = std::env::var_os("SystemRoot").context("SystemRoot がありません")?;
        let mut command = Command::new(std::path::PathBuf::from(root).join("System32").join("msiexec.exe"));
        command.arg("/i").arg(&path).arg("/norestart");
        if silent { command.arg("/qn"); }
        command.status()?
    } else {
        let mut command = Command::new(&path);
        command.current_dir(temp.path());
        if lifecycle.is_some() { command.arg("install"); }
        if silent { command.arg("--silent"); }
        command.status()?
    };
    ensure!(status.success(), "インストーラー終了コード: {:?}。登録しません", status.code());
    if let Some(l) = lifecycle { ensure!(super::lifecycle::detected(l)?.as_deref() == Some(release.version.as_str()), "OSの導入情報が期待値と一致しません"); }
    tx.execute("INSERT INTO installed (id, version, platform) VALUES (?1, ?2, ?3)", params![id, release.version, platform])?;
    tx.commit()?;
    println!("インストーラー正常終了・管理DB登録完了");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn digest_match() { assert!(verify_digest("abcd", "ABCD").is_ok()); }
    #[test]
    fn digest_mismatch() { assert!(verify_digest("abcd", "abce").is_err()); }
}
