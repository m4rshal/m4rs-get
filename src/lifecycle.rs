use super::{Registry, Release, Lifecycle, Result, Context, ensure, install};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use semver::Version;

pub(super) fn validate(l: &Lifecycle) -> Result<()> {
    let valid = |s: &str| !s.is_empty() && s.len() <= 128 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'_');
    ensure!(valid(&l.product_key) && valid(&l.owner_value) && valid(&l.owner), "不正な製品登録識別子");
    ensure!(l.strategy == "setup-cli-v1", "未対応の更新方式");
    Ok(())
}
pub(super) fn detected(l: &Lifecycle) -> Result<Option<String>> {
    validate(l)?;
    ensure!(cfg!(windows), "Windows のみ対応しています");
    let root = std::env::var_os("SystemRoot").context("SystemRoot がありません")?;
    let exe = std::path::PathBuf::from(root).join("System32").join("reg.exe");
    let key = format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{}", l.product_key);
    let output = std::process::Command::new(&exe).args(["query", &key, "/reg:64"]).output()?;
    if !output.status.success() {
        // 失敗時に権限エラーを未導入と誤認しないよう、親キーを確認する。
        let parent = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall";
        let listing = std::process::Command::new(&exe).args(["query", parent, "/reg:64"]).output()?;
        ensure!(listing.status.success(), "OS登録情報を確認できません");
        let text = String::from_utf8_lossy(&listing.stdout);
        let suffix = format!("\\{}", l.product_key.to_ascii_lowercase());
        ensure!(!text.lines().any(|line| line.trim().to_ascii_lowercase().ends_with(&suffix)), "製品登録情報の読み取りに失敗");
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let value = |name: &str| -> Option<String> {
        text.lines().find_map(|line| {
            let (n, rest) = line.trim().split_once(char::is_whitespace)?;
            if n != name { return None; }
            let rest = rest.trim_start();
            let (kind, value) = rest.split_once(char::is_whitespace)?;
            if kind != "REG_SZ" { return None; }
            Some(value.trim().to_owned())
        })
    };
    ensure!(value(&l.owner_value).as_deref() == Some(l.owner.as_str()), "製品登録の所有者が一致しません");
    let version = value("DisplayVersion").context("DisplayVersion がありません")?;
    Version::parse(&version)?;
    Ok(Some(version))
}

pub fn detect(registry: &Registry, id: &str) -> Result<()> {
    let p = install::platform()?;
    let release = stable(registry,id,p).context("対応する安定版がありません")?;
    let l = release.platforms.get(p).and_then(|p|p.lifecycle.as_ref()).context("OS検出は未対応です")?;
    match detected(l)? { Some(v) => println!("{id}\t{v}\tOS registered"), None => println!("{id}: 未検出") }
    Ok(())
}

fn installed(db: &rusqlite::Connection, id: &str) -> Result<Option<(String,String)>> {
    Ok(db.query_row("SELECT version, platform FROM installed WHERE id=?1", [id], |r| Ok((r.get(0)?,r.get(1)?))).optional()?)
}
fn stable<'a>(registry: &'a Registry, id: &str, platform: &str) -> Option<&'a Release> {
    registry.packages.get(id)?.versions.values()
        .filter(|r| r.platforms.contains_key(platform))
        .filter(|r| Version::parse(&r.version).is_ok_and(|v| v.pre.is_empty()))
        .max_by_key(|r| Version::parse(&r.version).ok())
}
fn candidates(db: &rusqlite::Connection, registry: &Registry) -> Result<Vec<(String,String,String)>> {
    let mut stmt = db.prepare("SELECT id, version, platform FROM installed ORDER BY id")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?)))?;
    let mut result = Vec::new();
    for row in rows {
        let (id, old, platform) = row?;
        if let Some(new) = stable(registry, &id, &platform) {
            if Version::parse(&new.version)? > Version::parse(&old)? { result.push((id,old,new.version.clone())); }
        }
    }
    Ok(result)
}
pub fn outdated(registry: &Registry) -> Result<()> {
    let rows = candidates(&install::database()?, registry)?;
    if rows.is_empty() { println!("更新可能なパッケージはありません。"); }
    for (id,old,new) in rows { println!("{id}\t{old} -> {new}"); }
    Ok(())
}
pub fn adopt(registry: &Registry, id: &str) -> Result<()> {
    let mut db = install::database()?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure!(installed(&tx,id)?.is_none(), "既に管理対象です");
    let platform = install::platform()?;
    let latest = stable(registry,id,platform).context("対応する安定版がありません")?;
    let l = latest.platforms.get(platform).and_then(|p|p.lifecycle.as_ref()).context("OS検出は未対応です")?;
    let version = detected(l)?.context("OS登録がありません")?;
    let release = registry.packages.get(id).and_then(|p|p.versions.get(&version)).context("導入済みバージョンが公式レジストリにありません")?;
    let old_l = release.platforms.get(platform).and_then(|p|p.lifecycle.as_ref()).context("非対応プラットフォーム")?;
    ensure!(same_product(l,old_l), "製品登録識別子が一致しません");
    tx.execute("INSERT INTO installed(id,version,platform) VALUES(?1,?2,?3)",params![id,version,platform])?;
    tx.commit()?;
    println!("管理対象に追加: {id} {version}");
    Ok(())
}

pub fn upgrade(registry: &Registry, id: Option<&str>, all: bool, dry_run: bool, silent: bool) -> Result<()> {
    if all {
        let rows = candidates(&install::database()?, registry)?;
        if rows.is_empty() { println!("更新可能なパッケージはありません。"); }
        for (id,_,_) in rows { change(registry,&id,"update",dry_run,silent)?; }
        Ok(())
    } else { change(registry,id.context("パッケージIDまたは --all が必要です")?,"update",dry_run,silent) }
}
pub fn change(registry: &Registry, id: &str, action: &str, dry_run: bool, silent: bool) -> Result<()> {
    let mut db = install::database()?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (old, platform) = installed(&tx,id)?.context("管理対象ではありません")?;
    ensure!(platform == install::platform()?, "プラットフォーム不一致");
    let pkg = registry.packages.get(id).context("公式レジストリにありません")?;
    let old_release = pkg.versions.get(&old).context("導入済みバージョンの配布物がありません")?;
    let old_l = old_release.platforms.get(&platform).and_then(|p|p.lifecycle.as_ref()).context("ライフサイクル未対応")?;
    ensure!(detected(old_l)?.as_deref() == Some(old.as_str()), "OS登録と管理DBのバージョンが一致しません");
    let release = if action == "update" {
        let latest = stable(registry,id,&platform).context("対応する安定版がありません")?;
        if Version::parse(&latest.version)? <= Version::parse(&old)? { println!("{id}: 最新版です"); return Ok(()); }
        latest
    } else { pkg.versions.get(&old).context("導入済みバージョンの配布物がありません")? };
    let target = release.platforms.get(&platform).context("非対応プラットフォーム")?;
    let l = target.lifecycle.as_ref().context("ライフサイクル未対応")?;
    ensure!(same_product(old_l,l), "製品登録識別子が一致しません");
    let asset = &target.installer;
    ensure!(asset.kind == "exe", "Setup EXE が必要です");
    println!("{id}: {action} {old} -> {}",release.version);
    if dry_run { println!("Dry run: ダウンロード・実行・登録変更なし"); return Ok(()); }
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("setup.exe");
    install::download(asset,&path)?;
    let mut command = std::process::Command::new(&path);
    command.current_dir(temp.path()).arg(action);
    if silent { command.arg("--silent"); }
    let status = command.status()?;
    ensure!(status.success(), "Setup終了コード: {:?}",status.code());
    if action == "uninstall" {
        ensure!(detected(l)?.is_none(), "OS登録が残っています。管理DBを保持します");
        tx.execute("DELETE FROM installed WHERE id=?1",[id])?;
    } else {
        ensure!(detected(l)?.as_deref() == Some(release.version.as_str()), "OS登録の確認に失敗しました。管理DBを保持します");
        tx.execute("UPDATE installed SET version=?1 WHERE id=?2",params![release.version,id])?;
    }
    tx.commit()?;
    println!("完了: {id} {action}");
    Ok(())
}

fn same_product(a: &Lifecycle, b: &Lifecycle) -> bool {
    a.product_key.eq_ignore_ascii_case(&b.product_key) && a.owner_value == b.owner_value && a.owner == b.owner && a.strategy == b.strategy
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lifecycle_validation() {
        let mut l = Lifecycle { product_key:"m4rshal.Debcli".into(), owner_value:"DebcliOwner".into(), owner:"m4rshal.Debcli".into(), strategy:"setup-cli-v1".into() };
        assert!(validate(&l).is_ok());
        l.product_key = r"foo\bar".into();
        assert!(validate(&l).is_err());
    }
}

pub fn verify(registry: &Registry) -> Result<()> {
    let db = install::database()?;
    let mut stmt = db.prepare("SELECT id, version, platform FROM installed ORDER BY id")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?)))?;
    let mut failed = false;
    for row in rows {
        let (id,version,platform) = row?;
        let result = (|| -> Result<()> {
            ensure!(platform == install::platform()?, "プラットフォーム不一致");
            let l = registry.packages.get(&id).and_then(|p|p.versions.get(&version)).and_then(|r|r.platforms.get(&platform)).and_then(|p|p.lifecycle.as_ref()).context("検出定義がありません")?;
            ensure!(detected(l)?.as_deref() == Some(version.as_str()), "OS登録と管理DBが一致しません");
            Ok(())
        })();
        match result { Ok(()) => println!("{id}\t{version}\tOK"), Err(e) => { failed = true; eprintln!("{id}\t{version}\tFAIL: {e:#}"); } }
    }
    ensure!(!failed, "整合性検証に失敗しました");
    println!("管理DB・OS登録の整合性検証完了");
    Ok(())
}
