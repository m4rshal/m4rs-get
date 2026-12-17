use std::{env,fs,io::{self,Write},path::{Path,PathBuf},process::Command};
type Result<T> = std::result::Result<T,Box<dyn std::error::Error>>;
const VERSION:&str=env!("M4RS_GET_VERSION");
const PAYLOAD:&[u8]=include_bytes!(env!("M4RS_GET_PAYLOAD"));
const OWNER:&str="m4rshal.M4rsGet";
fn fail<T>(s:&str)->Result<T>{Err(io::Error::other(s).into())}
fn safe_dir(p:&Path)->Result<()>{
    use std::os::windows::fs::MetadataExt;
    let m=fs::symlink_metadata(p)?;
    if !m.is_dir() || m.file_attributes()&0x400!=0{return fail("Unsafe directory");} Ok(())
}
fn safe_file(p:&Path)->Result<()>{
    use std::os::windows::fs::MetadataExt;
    let m=fs::symlink_metadata(p)?;
    if !m.is_file() || m.file_attributes()&0x400!=0{return fail("Unsafe file");} Ok(())
}
fn write_new(p:&Path,b:&[u8])->Result<()>{
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(p)?;
    f.write_all(b)?;f.sync_all()?;Ok(())
}
fn registry(action:&str,root:&Path,setup:&Path)->Result<()>{
    // Fixed script; paths and version passed as environment variables.
    let script=r#"$ErrorActionPreference='Stop'
$key='Software\Microsoft\Windows\CurrentVersion\Uninstall\m4rshal.M4rsGet'
$cu=[Microsoft.Win32.Registry]::CurrentUser
$old=$cu.OpenSubKey($key)
try {
 if($null -ne $old -and $old.GetValue('M4rsGetOwner') -ne 'm4rshal.M4rsGet'){throw 'Unknown product registration'}
 if($env:M4RS_ACTION -eq 'status'){
   if($null -eq $old){Write-Output 'Registered: false'}else{Write-Output ('Registered: '+$old.GetValue('DisplayVersion'))}
   exit 0
 }
 if($env:M4RS_ACTION -eq 'check'){exit 0}
}finally{if($null -ne $old){$old.Dispose()}}
$k=$cu.CreateSubKey('Environment')
try{
 $raw=$k.GetValue('Path','',[Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
 $kind=[Microsoft.Win32.RegistryValueKind]::ExpandString
 if($k.GetValueNames() -contains 'Path'){$kind=$k.GetValueKind('Path')}
 if($kind -ne [Microsoft.Win32.RegistryValueKind]::String -and $kind -ne [Microsoft.Win32.RegistryValueKind]::ExpandString){throw 'Unsupported PATH type'}
 $parts=@();if($raw -ne ''){$parts=@($raw -split ';')}
 $bin=Join-Path $env:M4RS_ROOT 'bin'
 $matches=@($parts|Where-Object {$_.TrimEnd('\') -ieq $bin.TrimEnd('\')})
 if($env:M4RS_ACTION -eq 'uninstall'){
   if($matches.Count -gt 0){$parts=@($parts|Where-Object {$_.TrimEnd('\') -ine $bin.TrimEnd('\')});$k.SetValue('Path',($parts -join ';'),$kind)}
   $cu.DeleteSubKeyTree($key,$false)
 }else{
   if($matches.Count -eq 0){$parts+=$bin;$k.SetValue('Path',($parts -join ';'),$kind)}
   $p=$cu.CreateSubKey($key)
   try{
     $p.SetValue('M4rsGetOwner','m4rshal.M4rsGet')
     $p.SetValue('DisplayName','m4rs-get')
     $p.SetValue('DisplayVersion',$env:M4RS_VERSION)
     $p.SetValue('Publisher','m4rshal')
     $p.SetValue('InstallLocation',$env:M4RS_ROOT)
     $p.SetValue('UninstallString',('"' + $env:M4RS_SETUP + '" uninstall'))
     $p.SetValue('QuietUninstallString',('"' + $env:M4RS_SETUP + '" uninstall --silent'))
   }finally{$p.Dispose()}
 }
}finally{$k.Dispose()}"#;
    let system=PathBuf::from(env::var_os("SystemRoot").ok_or_else(||io::Error::other("SystemRoot missing"))?);
    let status=Command::new(system.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
      .args(["-NoProfile","-NonInteractive","-Command",script])
      .env("M4RS_ACTION",action).env("M4RS_ROOT",root).env("M4RS_SETUP",setup).env("M4RS_VERSION",VERSION).status()?;
    if !status.success(){return fail("Registry/PATH operation failed");} Ok(())
}
fn version_key(v:&str)->Result<(u64,u64,u64,u64,u64)>{
    let (core,pre)=v.split_once('-').unwrap_or((v,""));
    let n:Vec<u64>=core.split('.').map(str::parse).collect::<std::result::Result<_,_>>()?;
    if n.len()!=3{return fail("Invalid version");}
    let rank=if pre.is_empty(){(3,0)}else if let Some(a)=pre.strip_prefix("alpha."){(0,a.parse()?)}else if let Some(b)=pre.strip_prefix("beta."){(1,b.parse()?)}else if let Some(r)=pre.strip_prefix("rc."){(2,r.parse()?)}else{return fail("Unsupported prerelease");};
    Ok((n[0],n[1],n[2],rank.0,rank.1))
}
fn run()->Result<()>{
    let mut action=None;let mut silent=false;
    for a in env::args().skip(1){match a.as_str(){
      "--version"|"-V"=>{println!("m4rs-get Setup {VERSION}");return Ok(())},
      "--help"|"-h"=>{println!("setup [install|update|repair|uninstall|status] [--silent]");return Ok(())},
      "--silent" if !silent=>silent=true,
      "install"|"update"|"repair"|"uninstall"|"status" if action.is_none()=>action=Some(a),
      _=>return fail("Invalid argument")
    }}
    let action=action.as_deref().unwrap_or("install");
    let local=PathBuf::from(env::var_os("LOCALAPPDATA").ok_or_else(||io::Error::other("LOCALAPPDATA missing"))?);
    if !local.is_absolute(){return fail("Invalid LOCALAPPDATA");}
    let programs=local.join("Programs");let root=programs.join("m4rs-get");
    let bin=root.join("bin");let target=bin.join("m4rs-get.exe");let marker=root.join(".m4rs-get-owned");
    registry("check",&root,Path::new(""))?;
    if action=="status"{registry("status",&root,Path::new(""))?;println!("Binary: {} ({})",target.display(),target.is_file());return Ok(())}
    if !silent{print!("{action} m4rs-get {VERSION}? [y/N] ");io::stdout().flush()?;let mut s=String::new();io::stdin().read_line(&mut s)?;if !matches!(s.trim().to_ascii_lowercase().as_str(),"y"|"yes"){std::process::exit(1602);}}
    fs::create_dir_all(&programs)?;safe_dir(&programs)?;
    if root.exists(){safe_dir(&root)?;safe_file(&marker)?;if fs::read(&marker)?!=OWNER.as_bytes(){return fail("Unknown installation directory");}}
    else{if action!="install"{return fail("Installation not found");}fs::create_dir(&root)?;write_new(&marker,OWNER.as_bytes())?;}
    let lp=root.join(".setup.lock");if lp.exists(){safe_file(&lp)?;}
    let lock=fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(lp)?;lock.try_lock()?;
    if bin.exists(){safe_dir(&bin)?;}else{fs::create_dir(&bin)?;}
    let next=bin.join("m4rs-get.exe.new");let old=bin.join("m4rs-get.exe.old");
    if next.exists()||old.exists(){return fail("Interrupted operation; inspect .new/.old");}
    if target.exists(){safe_file(&target)?;}
    let version_file=root.join("version.txt");
    if version_file.exists(){safe_file(&version_file)?;if version_key(fs::read_to_string(&version_file)?.trim())?>version_key(VERSION)?{return fail("Older Setup cannot modify newer installation");}}
    if action=="uninstall"{
      if target.exists(){fs::rename(&target,&old)?;}
      if let Err(e)=registry("uninstall",&root,Path::new("")){if old.exists(){let _=fs::rename(&old,&target);}return Err(e);}
      if old.exists(){fs::remove_file(&old)?;}if version_file.exists(){fs::remove_file(&version_file)?;}
      println!("Uninstalled. Package DB and cache retained.");return Ok(())
    }
    if action!="install"&&!target.exists(){return fail("Installation not found");}
    let sd=root.join("setup");if sd.exists(){safe_dir(&sd)?;}else{fs::create_dir(&sd)?;}
    let own=fs::read(env::current_exe()?)?;
    let mut suffix=0u32;
    let persistent=loop {
        let name=if suffix==0 {format!("m4rs-get-Setup-{VERSION}.exe")} else {format!("m4rs-get-Setup-{VERSION}-{suffix}.exe")};
        let candidate=sd.join(name);
        match fs::symlink_metadata(&candidate) {
            Ok(_)=>{safe_file(&candidate)?;if fs::read(&candidate)?==own{break candidate;}}
            Err(e) if e.kind()==io::ErrorKind::NotFound=>{write_new(&candidate,&own)?;break candidate;}
            Err(e)=>return Err(e.into()),
        }
        suffix=suffix.checked_add(1).ok_or_else(||io::Error::other("Setup name exhausted"))?;
    };
    write_new(&next,PAYLOAD)?;
    let had=target.exists();
    if had{if let Err(e)=fs::rename(&target,&old){let _=fs::remove_file(&next);return Err(e.into());}}
    if let Err(e)=fs::rename(&next,&target){if had{let _=fs::rename(&old,&target);}let _=fs::remove_file(&next);return Err(e.into());}
    if let Err(e)=registry("install",&root,&persistent){let _=fs::remove_file(&target);if had{let _=fs::rename(&old,&target);}return Err(e);}
    fs::write(&version_file,VERSION)?;
    if had{fs::remove_file(&old)?;}
    println!("m4rs-get {VERSION} installed. Open a new terminal or sign out/in to refresh PATH.");Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("Setup: {e}");std::process::exit(1);}}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_order() {
        let versions=["0.1.0-alpha.9","0.1.0-alpha.10","0.1.0-beta.1","0.1.0-rc.1","0.1.0-rc.2","0.1.0","0.2.0-alpha.1"];
        for pair in versions.windows(2) { assert!(version_key(pair[0]).unwrap()<version_key(pair[1]).unwrap()); }
        assert!(version_key("0.1.0-unknown.1").is_err());
    }
}
