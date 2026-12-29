use std::path::PathBuf;
use std::thread;

use crossbeam_channel::{bounded, Receiver};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES_LATEST_API: &str =
    "https://api.github.com/repos/rukshanchamindu/ear-pc/releases/latest";
pub const SETUP_ASSET_SUFFIX: &str = "setup-x86_64.exe";
pub const PORTABLE_ASSET_SUFFIX: &str = "portable-x86_64.exe";
pub const LEGACY_PORTABLE_SUFFIX: &str = "windows-x86_64.exe";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub version: String,
    pub html_url: String,
    pub asset_name: String,
    pub download_url: String,
    pub sha256_url: Option<String>,
    pub is_installer: bool,
}

#[derive(Debug, Clone)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Downloading,
    Installing,
    Error(String),
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let s = raw.trim();
    let s = s.strip_prefix("ear-pc-").unwrap_or(s);
    let s = s.trim_start_matches(['v', 'V']);
    let core = s.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(new)) => new > cur,
        _ => false,
    }
}

#[cfg(test)]
pub fn parse_sha256_line(text: &str) -> Option<String> {
    let token = text.trim().split_whitespace().next()?;
    if token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(token.to_ascii_lowercase())
    } else {
        None
    }
}

pub fn is_installed_copy() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let lower = exe.to_string_lossy().to_ascii_lowercase();
    lower.contains("\\programs\\ear-pc\\")
}

/// Checks GitHub Releases on a background thread and wakes `egui` when done.
pub fn spawn_check(egui_ctx: egui::Context) -> Receiver<Result<Option<ReleaseInfo>, String>> {
    let (tx, rx) = bounded(1);
    thread::Builder::new()
        .name("ear-update-check".to_string())
        .spawn(move || {
            let res = check_latest_release();
            let _ = tx.send(res);
            egui_ctx.request_repaint();
        })
        .expect("failed to spawn update checker thread");
    rx
}

/// Downloads the chosen asset (verifying SHA-256 if published) and launches
/// either the Inno Setup installer or a clean portable exe swap script.
pub fn spawn_download_and_install(
    info: ReleaseInfo,
    egui_ctx: egui::Context,
) -> Receiver<Result<(), String>> {
    let (tx, rx) = bounded(1);
    thread::Builder::new()
        .name("ear-update-install".to_string())
        .spawn(move || {
            let res = download_and_install(&info);
            let _ = tx.send(res);
            egui_ctx.request_repaint();
        })
        .expect("failed to spawn updater install thread");
    rx
}

#[cfg(windows)]
fn powershell_hidden(script: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to invoke PowerShell: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("Update helper exited with {}", output.status)
        } else {
            stderr
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(windows)]
fn check_latest_release() -> Result<Option<ReleaseInfo>, String> {
    let (pref_suffix, fallback_suffix) = if is_installed_copy() {
        (SETUP_ASSET_SUFFIX, PORTABLE_ASSET_SUFFIX)
    } else {
        (PORTABLE_ASSET_SUFFIX, SETUP_ASSET_SUFFIX)
    };
    let script = format!(
        r#"$ErrorActionPreference = 'Stop'
$r = Invoke-RestMethod -Uri '{api}' -Headers @{{ 'User-Agent' = 'ear-pc-updater' }} -TimeoutSec 15
$tag = [string]$r.tag_name
$html = [string]$r.html_url
$pref = $r.assets | Where-Object {{ $_.name -like '*{pref}' }} | Select-Object -First 1
$fallback = $r.assets | Where-Object {{ $_.name -like '*{fallback}' }} | Select-Object -First 1
$legacy = $r.assets | Where-Object {{ $_.name -like '*{legacy}' }} | Select-Object -First 1
$asset = if ($pref) {{ $pref }} elseif ($fallback) {{ $fallback }} else {{ $legacy }}
if (-not $asset) {{ throw 'No Windows x86_64 release asset found.' }}
$shaName = "$($asset.name).sha256"
$shaAsset = $r.assets | Where-Object {{ $_.name -eq $shaName }} | Select-Object -First 1
$shaUrl = if ($shaAsset) {{ [string]$shaAsset.browser_download_url }} else {{ '' }}
Write-Output "$tag`n$html`n$($asset.name)`n$($asset.browser_download_url)`n$shaUrl""#,
        api = RELEASES_LATEST_API,
        pref = pref_suffix,
        fallback = fallback_suffix,
        legacy = LEGACY_PORTABLE_SUFFIX,
    );

    let out = powershell_hidden(&script)?;
    parse_release_output(&out, CURRENT_VERSION)
}

#[cfg(not(windows))]
fn check_latest_release() -> Result<Option<ReleaseInfo>, String> {
    Err("In-app updates are only supported on Windows.".to_string())
}

fn parse_release_output(out: &str, current_version: &str) -> Result<Option<ReleaseInfo>, String> {
    let lines: Vec<&str> = out.lines().map(str::trim).collect();
    if lines.len() < 4 {
        return Err("Unexpected response while checking GitHub Releases.".to_string());
    }
    let tag = lines[0].to_string();
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    if !is_newer_version(current_version, &tag) {
        return Ok(None);
    }
    let html_url = lines[1].to_string();
    let asset_name = lines[2].to_string();
    let download_url = lines[3].to_string();
    let sha256_url = lines
        .get(4)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let is_installer = asset_name.to_ascii_lowercase().ends_with(SETUP_ASSET_SUFFIX);

    Ok(Some(ReleaseInfo {
        tag,
        version,
        html_url,
        asset_name,
        download_url,
        sha256_url,
        is_installer,
    }))
}

fn temp_update_dir() -> PathBuf {
    std::env::temp_dir().join("ear-pc-update")
}

#[cfg(windows)]
fn download_and_install(info: &ReleaseInfo) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let dir = temp_update_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create temp folder: {e}"))?;
    let dest = dir.join(&info.asset_name);

    let sha_block = match &info.sha256_url {
        Some(sha_url) => format!(
            r#"$shaText = (Invoke-RestMethod -Uri '{sha_url}' -Headers @{{ 'User-Agent' = 'ear-pc-updater' }} -TimeoutSec 15)
$expected = ($shaText.Trim() -split '\s+')[0].ToLower()
$actual = (Get-FileHash -Path '{dest}' -Algorithm SHA256).Hash.ToLower()
if ($expected.Length -eq 64 -and $actual -ne $expected) {{
    Remove-Item -Path '{dest}' -Force -ErrorAction SilentlyContinue
    throw "SHA-256 checksum mismatch (expected $expected, got $actual)."
}}"#,
            sha_url = ps_escape(sha_url),
            dest = ps_escape(&dest.display().to_string()),
        ),
        None => String::new(),
    };

    let dl_script = format!(
        r#"$ErrorActionPreference = 'Stop'
Invoke-WebRequest -Uri '{url}' -OutFile '{dest}' -Headers @{{ 'User-Agent' = 'ear-pc-updater' }} -UseBasicParsing -TimeoutSec 120
{sha_block}"#,
        url = ps_escape(&info.download_url),
        dest = ps_escape(&dest.display().to_string()),
        sha_block = sha_block,
    );
    powershell_hidden(&dl_script)?;

    let current_exe =
        std::env::current_exe().map_err(|e| format!("Failed to resolve current exe: {e}"))?;

    if info.is_installer {
        // Wait for the silent installer to finish, then relaunch the updated app.
        let install_script = format!(
            r#"Start-Sleep -Milliseconds 600
Start-Process -FilePath '{installer}' -ArgumentList '/SILENT','/CLOSEAPPLICATIONS' -Wait
Remove-Item -Path '{installer}' -Force -ErrorAction SilentlyContinue
if (Test-Path '{app}') {{ Start-Process -FilePath '{app}' }}"#,
            installer = ps_escape(&dest.display().to_string()),
            app = ps_escape(&current_exe.display().to_string()),
        );
        Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &install_script])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to launch installer helper: {e}"))?;
        Ok(())
    } else {
        let swap_script = format!(
            r#"Start-Sleep -Milliseconds 1500
Copy-Item -Path '{src}' -Destination '{dst}' -Force
Remove-Item -Path '{src}' -Force -ErrorAction SilentlyContinue
Start-Process -FilePath '{dst}'"#,
            src = ps_escape(&dest.display().to_string()),
            dst = ps_escape(&current_exe.display().to_string()),
        );
        Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &swap_script])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to start update swap helper: {e}"))?;
        Ok(())
    }
}

#[cfg(not(windows))]
fn download_and_install(_info: &ReleaseInfo) -> Result<(), String> {
    let _ = temp_update_dir;
    Err("In-app updates are only supported on Windows.".to_string())
}

fn ps_escape(s: &str) -> String {
    s.replace('\'', "''")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_semver_and_compare() {
        assert_eq!(parse_semver("0.2.0"), Some((0, 2, 0)));
        assert_eq!(parse_semver("ear-pc-v0.3.0"), Some((0, 3, 0)));
        assert_eq!(parse_semver("v1.10.3"), Some((1, 10, 3)));
        assert_eq!(parse_semver("v0.2.1-beta.1"), Some((0, 2, 1)));
        assert_eq!(parse_semver("1.2"), Some((1, 2, 0)));
        assert_eq!(parse_semver("invalid"), None);
        assert_eq!(parse_semver("1.2.3.4"), None);

        assert!(is_newer_version("0.2.0", "v0.2.1"));
        assert!(is_newer_version("0.9.9", "0.10.0"));
        assert!(!is_newer_version("0.2.0", "v0.2.0"));
        assert!(!is_newer_version("0.2.1", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "not-a-version"));
    }

    #[test]
    fn test_parse_sha256_line() {
        let valid = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  ear-pc-setup-x86_64.exe";
        assert_eq!(
            parse_sha256_line(valid).as_deref(),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
        assert_eq!(parse_sha256_line("short  file.exe"), None);
        assert_eq!(parse_sha256_line(""), None);
    }

    #[test]
    fn test_parse_release_output_detects_update_and_installer() {
        let raw = "v0.3.0\nhttps://github.com/rukshanchamindu/ear-pc/releases/tag/v0.3.0\near-pc-v0.3.0-setup-x86_64.exe\nhttps://example.com/setup.exe\nhttps://example.com/setup.exe.sha256";
        let info = parse_release_output(raw, "0.2.0")
            .expect("parse ok")
            .expect("should be newer");
        assert_eq!(info.tag, "v0.3.0");
        assert_eq!(info.version, "0.3.0");
        assert!(info.is_installer);
        assert!(info.sha256_url.is_some());

        // Same version returns Ok(None)
        let same = parse_release_output(raw, "0.3.0").expect("parse ok");
        assert!(same.is_none());
    }

    #[test]
    fn test_ps_escape_single_quotes() {
        assert_eq!(ps_escape("C:\\User's\\ear-pc.exe"), "C:\\User''s\\ear-pc.exe");
    }
}
