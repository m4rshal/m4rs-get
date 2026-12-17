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

pub fn run(prerelease: bool, check: bool) -> Result<()> {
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
    // Do not launch Setup while the installed executable is still running.
    let dir = tempfile::tempdir()?;
    let path = dir.path().join(&name);
    install::download(&Asset { kind:"exe".into(), url:expected_url, sha256:digest.into() }, &path)?;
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
        let releases = [release("v0.2.0-alpha.1",false,true), release("v0.1.0",false,false), release("v1.0.0",true,false)];
        assert_eq!(select(&releases,false).unwrap().1.to_string(),"0.1.0");
        assert_eq!(select(&releases,true).unwrap().1.to_string(),"0.2.0-alpha.1");
    }
}
