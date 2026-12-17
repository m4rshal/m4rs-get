use super::{Asset, Context, Result, ensure, install, security};
use serde::Deserialize;
use semver::Version;
use std::{io::Read, time::Duration};

const API: &str = "https://api.github.com/repos/m4rshal/m4rs-get/releases?per_page=100";
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<ReleaseAsset>,
}
#[derive(Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

fn select(releases: &[Release], prerelease: bool) -> Option<(&Release, Version)> {
    releases.iter().filter(|r| !r.draft && (prerelease || !r.prerelease))
        .filter_map(|r| {
            let version = Version::parse(r.tag_name.strip_prefix('v')?).ok()?;
            if !prerelease && !version.pre.is_empty() { return None; }
            Some((r, version))
        }).max_by(|a,b| a.1.cmp_precedence(&b.1))
}

pub fn run(prerelease: bool, check: bool, download_only: bool) -> Result<()> {
    ensure!(install::platform()? == "windows-x64", "Windows x64 のみ対応");
    let current = Version::parse(env!("CARGO_PKG_VERSION"))?;
    let client = reqwest::blocking::Client::builder().https_only(true)
        .redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(30))
        .user_agent(concat!("m4rs-get/", env!("CARGO_PKG_VERSION"))).build()?;
    let response = client.get(API).send()?.error_for_status()?;
    ensure!(response.status().is_success(), "Release API取得失敗");
    let mut bytes = Vec::new();
    response.take(8 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 8 * 1024 * 1024, "Release API応答が大きすぎます");
    security::reject_duplicates(&bytes)?;
    let releases: Vec<Release> = serde_json::from_slice(&bytes)?;
    let Some((release, version)) = select(&releases, prerelease) else {
        println!("対象の公開リリースはありません。"); return Ok(());
    };
    println!("Current: {current}\nLatest: {version}");
    if version.cmp_precedence(&current).is_le() { println!("更新対象なし"); return Ok(()); }
    let name = format!("m4rs-get-Setup-{version}-windows-x64.exe");
    let asset = release.assets.iter().find(|a| a.name == name).context("対応するSetupがありません")?;
    let expected_url = format!("https://github.com/m4rshal/m4rs-get/releases/download/{}/{name}", release.tag_name);
    ensure!(asset.browser_download_url == expected_url, "Setup URL不一致");
    let digest = asset.digest.as_deref().and_then(|s| s.strip_prefix("sha256:")).context("GitHub SHA-256 がありません")?;
    ensure!(digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()), "不正なSHA-256");
    if check { println!("更新可能: {version}"); return Ok(()); }
    if !download_only { ensure_installed()?; }
    // Download and verify before handing off to the updater.
    let dir = tempfile::tempdir()?;
    let path = dir.path().join(&name);
    install::download(&Asset { kind:"exe".into(), url:expected_url, sha256:digest.into() }, &path)?;
    if !download_only {
        launch_helper(&path, &name, digest, &version.to_string())?;
        let _ = dir.keep();
        println!("更新処理を引き継ぎました。完了メッセージを確認してください。");
        return Ok(());
    }
    let dir_path = dir.keep();
    println!("Setup取得完了: {}", dir_path.join(&name).display());
    println!("m4rs-get終了後、次のコマンドで更新してください。");
    println!("& '{}' update --silent", dir_path.join(&name).display().to_string().replace('\'', "''"));
    println!("適用後はダウンロードした一時ディレクトリを削除できます。");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn release(tag: &str, draft: bool, prerelease: bool) -> Release {
        Release { tag_name:tag.into(), draft, prerelease, assets:vec![] }
    }
    #[test]
    fn select_channel() {
        let releases = [release("v0.2.0-alpha.1",false,true), release("v0.2.0-rc.1",false,true), release("v0.1.0",false,false), release("v1.0.0",true,false)];
        assert_eq!(select(&releases,false).unwrap().1.to_string(),"0.1.0");
        assert_eq!(select(&releases,true).unwrap().1.to_string(),"0.2.0-rc.1");
    }
}

fn ensure_installed() -> Result<()> {
    let local = std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA がありません")?;
    let expected = std::path::PathBuf::from(local).join("Programs").join("m4rs-get").join("bin").join("m4rs-get.exe");
    let actual = std::env::current_exe()?.canonicalize()?;
    ensure!(actual == expected.canonicalize()?, "Setup導入済みCLIから実行してください（開発版は --download-only を使用）");
    Ok(())
}

fn launch_helper(path: &std::path::Path, name: &str, digest: &str, version: &str) -> Result<()> {
    let parent = path.parent().context("Setup directory missing")?;
    let system = std::env::var_os("SystemRoot").context("SystemRoot missing")?;
    let ps = std::path::PathBuf::from(system).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    // The helper opens a process handle before signaling readiness. The caller exits
    // only after that signal; the helper waits on the handle, not a fixed delay.
    let script = r#"$ErrorActionPreference='Stop'
try {
    $p=[System.Diagnostics.Process]::GetProcessById([int]$env:M4RS_UPDATE_PID)
    $null=$p.Handle
    [IO.File]::WriteAllText((Join-Path $env:M4RS_UPDATE_DIR 'ready'),'ready')
    if(-not $p.WaitForExit(60000)){throw 'CLI exit timeout'}
    $p.Dispose()
    $setup=Join-Path $env:M4RS_UPDATE_DIR $env:M4RS_UPDATE_NAME
    if((Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash -ine $env:M4RS_UPDATE_HASH){throw 'SHA-256 mismatch before execution'}
    & $setup update --silent
    if($LASTEXITCODE -ne 0){throw "Setup failed: $LASTEXITCODE"}
    $cli=Join-Path $env:LOCALAPPDATA 'Programs\m4rs-get\bin\m4rs-get.exe'
    $actual=& $cli --version
    if($LASTEXITCODE -ne 0 -or $actual -cne ('m4rs-get '+$env:M4RS_UPDATE_VERSION)){throw 'Updated CLI version mismatch'}
    Write-Host "Self-update complete: $actual"
    Remove-Item -LiteralPath $setup -Force
    Remove-Item -LiteralPath (Join-Path $env:M4RS_UPDATE_DIR 'ready') -Force
    Remove-Item -LiteralPath $env:M4RS_UPDATE_DIR
    exit 0
}catch{
    [Console]::Error.WriteLine("Self-update failed: $_")
    [Console]::Error.WriteLine("Setup retained: "+$env:M4RS_UPDATE_DIR)
    exit 1
}"#;
    let mut child = std::process::Command::new(ps)
        .args(["-NoProfile","-NonInteractive","-Command",script])
        .env("M4RS_UPDATE_PID",std::process::id().to_string())
        .env("M4RS_UPDATE_DIR",parent)
        .env("M4RS_UPDATE_NAME",name)
        .env("M4RS_UPDATE_HASH",digest)
        .env("M4RS_UPDATE_VERSION",version)
        .spawn()?;
    let start = std::time::Instant::now();
    loop {
        if parent.join("ready").is_file() { return Ok(()); }
        if let Some(status) = child.try_wait()? { anyhow::bail!("Updater exited before handoff: {status}"); }
        if start.elapsed() > Duration::from_secs(15) {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("Updater handoff timeout");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
