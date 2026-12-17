use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::Duration;

pub const DEFAULT_PROXY: &str = "http://127.0.0.1:40000";
pub const DEFAULT_INTERVAL_SECS: u64 = 180;
pub const TRACE_URL: &str = "https://www.cloudflare.com/cdn-cgi/trace";
pub const MAX_ATTEMPTS: u32 = 15;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub proxy: String,
    pub interval_secs: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            proxy: DEFAULT_PROXY.to_string(),
            interval_secs: DEFAULT_INTERVAL_SECS,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RuntimeState {
    pub pid: Option<u32>,
    pub mode: Option<String>,
    pub running: bool,
    pub interval_secs: Option<u64>,
    pub seconds_left: Option<u64>,
    pub current_ip: Option<String>,
    pub last_status: Option<String>,
    pub updated_at_unix: Option<u64>,
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("warp-ip-rotator")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn state_path() -> PathBuf {
    config_dir().join("state.json")
}

fn ensure_config_dir() -> io::Result<()> {
    fs::create_dir_all(config_dir())
}

pub fn load_config() -> Config {
    let path = config_path();
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_config(config: &Config) -> io::Result<()> {
    ensure_config_dir()?;
    let data = serde_json::to_string_pretty(config).map_err(io::Error::other)?;
    fs::write(config_path(), data)
}

pub fn load_state() -> RuntimeState {
    let path = state_path();
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_state(state: &RuntimeState) -> io::Result<()> {
    ensure_config_dir()?;
    let data = serde_json::to_string_pretty(state).map_err(io::Error::other)?;
    fs::write(state_path(), data)
}

pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn fetch_ip(proxy: &str) -> Result<String, String> {
    let output = Command::new("curl")
        .args(["-s", "--max-time", "10", "--proxy", proxy, TRACE_URL])
        .output()
        .map_err(|e| format!("failed to run curl: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if stderr.is_empty() {
            return Err(format!("curl exited with status {}", output.status));
        }
        return Err(format!("curl failed: {stderr}"));
    }

    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        if let Some(ip) = line.strip_prefix("ip=") {
            let ip = ip.trim();
            if !ip.is_empty() {
                return Ok(ip.to_string());
            }
        }
    }
    Err("could not parse IP from Cloudflare trace response".to_string())
}

pub fn warp_status() -> String {
    let output = Command::new("warp-cli")
        .args(["status"])
        .output();
    match output {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !text.is_empty() {
                // Keep it compact: first meaningful line.
                text.lines()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("unknown")
                    .trim()
                    .to_string()
            } else {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                if err.is_empty() {
                    "unknown".to_string()
                } else {
                    err
                }
            }
        }
        Err(e) => format!("warp-cli unavailable: {e}"),
    }
}

pub fn rotate_ip(proxy: &str, previous_ip: Option<&str>) -> Result<String, String> {
    let mut last_seen: Option<String> = None;

    for _attempt in 1..=MAX_ATTEMPTS {
        let _ = Command::new("warp-cli").arg("disconnect").output();
        let _ = Command::new("warp-cli").arg("connect").output();
        thread::sleep(Duration::from_secs(1));

        match fetch_ip(proxy) {
            Ok(current) => {
                let changed = match previous_ip {
                    Some(prev) => current != prev,
                    None => true,
                };
                if changed {
                    return Ok(current);
                }
                last_seen = Some(current);
            }
            Err(_) => {
                // retry
            }
        }
    }

    match last_seen {
        Some(ip) => Ok(ip),
        None => fetch_ip(proxy).map_err(|e| format!("failed to fetch IP after rotation attempts: {e}")),
    }
}

pub fn is_pid_running(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    // /proc check is simple and reliable on Linux.
    PathBuf::from(format!("/proc/{pid}")).exists()
}

pub fn stop_running_process() -> Result<Option<u32>, String> {
    let state = load_state();
    let Some(pid) = state.pid else {
        return Ok(None);
    };
    if !state.running && !is_pid_running(pid) {
        return Ok(None);
    }
    if !is_pid_running(pid) {
        // stale state
        let mut s = state;
        s.running = false;
        s.pid = None;
        s.mode = None;
        s.seconds_left = None;
        s.updated_at_unix = Some(now_unix());
        let _ = save_state(&s);
        return Ok(None);
    }

    // SIGTERM
    let status = Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .status()
        .map_err(|e| format!("failed to send SIGTERM to pid {pid}: {e}"))?;
    if !status.success() {
        return Err(format!("failed to stop pid {pid} (kill exited with {status})"));
    }

    // Give it a moment to exit.
    for _ in 0..20 {
        if !is_pid_running(pid) {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }

    let mut s = load_state();
    s.running = false;
    s.pid = None;
    s.mode = None;
    s.seconds_left = None;
    s.last_status = Some(format!("Stopped process {pid}"));
    s.updated_at_unix = Some(now_unix());
    let _ = save_state(&s);
    Ok(Some(pid))
}

pub fn format_seconds(secs: u64) -> String {
    let m = secs / 60;
    let s = secs % 60;
    if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("{s}s")
    }
}

pub const RELEASES_API_LATEST: &str =
    "https://api.github.com/repos/JashanSingla/warp-ip-rotator/releases/latest";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub html_url: Option<String>,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallKind {
    AppImage,
    Deb,
    Standalone,
}

impl InstallKind {
    pub fn label(self) -> &'static str {
        match self {
            InstallKind::AppImage => "AppImage",
            InstallKind::Deb => "deb package",
            InstallKind::Standalone => "standalone binary",
        }
    }
}

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn normalize_version(v: &str) -> String {
    v.trim().trim_start_matches('v').trim().to_string()
}

fn parse_version_nums(v: &str) -> Option<(u64, u64, u64)> {
    let n = normalize_version(v);
    let mut parts = n.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0")
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .unwrap_or("0")
        .parse()
        .ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    match (parse_version_nums(latest), parse_version_nums(current)) {
        (Some(l), Some(c)) => l > c,
        _ => normalize_version(latest) != normalize_version(current),
    }
}

pub fn detect_install_kind() -> InstallKind {
    if let Ok(appimage) = std::env::var("APPIMAGE") {
        if !appimage.trim().is_empty() {
            return InstallKind::AppImage;
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Ok(out) = Command::new("dpkg").args(["-S"]).arg(&exe).output() {
            if out.status.success() {
                return InstallKind::Deb;
            }
        }
        // Common deb install path fallback.
        if exe.starts_with("/usr/") {
            // If installed via package manager path, prefer deb flow when dpkg exists.
            if Command::new("dpkg").arg("--version").output().is_ok() {
                // But don't force deb if dpkg doesn't own it; standalone is safer.
            }
        }
    }

    InstallKind::Standalone
}

pub fn fetch_latest_release() -> Result<ReleaseInfo, String> {
    let output = Command::new("curl")
        .args([
            "-fsSL",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: warp-ip-rotator-updater",
            RELEASES_API_LATEST,
        ])
        .output()
        .map_err(|e| format!("failed to run curl: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        return Err(format!("failed to fetch latest release: {msg}"));
    }

    serde_json::from_slice::<ReleaseInfo>(&output.stdout)
        .map_err(|e| format!("failed to parse release JSON: {e}"))
}

fn arch_asset_suffixes(kind: InstallKind) -> Vec<&'static str> {
    match kind {
        InstallKind::AppImage => vec!["x86_64.AppImage", "amd64.AppImage"],
        InstallKind::Deb => vec!["_amd64.deb", "amd64.deb", "x86_64.deb"],
        InstallKind::Standalone => vec!["linux-x86_64.tar.gz", "x86_64.tar.gz"],
    }
}

pub fn select_release_asset(release: &ReleaseInfo, kind: InstallKind) -> Option<ReleaseAsset> {
    let suffixes = arch_asset_suffixes(kind);
    for s in suffixes {
        if let Some(a) = release.assets.iter().find(|a| a.name.ends_with(s) || a.name.contains(s)) {
            return Some(a.clone());
        }
    }
    None
}


fn download_to(path: &std::path::Path, url: &str) -> Result<(), String> {
    let out = Command::new("curl")
        .args(["-fL", "--retry", "3", "-o"])
        .arg(path)
        .arg(url)
        .output()
        .map_err(|e| format!("failed to run curl: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        return Err(format!("download failed: {msg}"));
    }
    let meta = std::fs::metadata(path).map_err(|e| format!("downloaded file missing: {e}"))?;
    if meta.len() == 0 {
        return Err("downloaded file is empty".to_string());
    }
    Ok(())
}

fn make_executable(path: &std::path::Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(path)
            .map_err(|e| format!("failed to stat {}: {e}", path.display()))?
            .permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(path, perms)
            .map_err(|e| format!("failed to chmod {}: {e}", path.display()))?;
    }
    Ok(())
}

fn can_write_to(path: &std::path::Path) -> bool {
    if let Some(parent) = path.parent() {
        if std::fs::metadata(parent).map(|m| !m.permissions().readonly()).unwrap_or(false) {
            // Try a real probe.
            let probe = parent.join(format!(".warp-update-probe-{}", std::process::id()));
            if std::fs::write(&probe, b"").is_ok() {
                let _ = std::fs::remove_file(&probe);
                return true;
            }
        }
    }
    false
}

fn install_file_with_privileges(src: &std::path::Path, dest: &std::path::Path, mode: &str) -> Result<(), String> {
    let src_s = src.to_string_lossy().to_string();
    let dest_s = dest.to_string_lossy().to_string();

    // Try direct move/copy first.
    if can_write_to(dest) {
        // On same filesystem rename is best; fallback to copy.
        if std::fs::rename(src, dest).is_err() {
            std::fs::copy(src, dest).map_err(|e| format!("failed to copy to {}: {e}", dest.display()))?;
            let _ = std::fs::remove_file(src);
        }
        make_executable(dest)?;
        return Ok(());
    }

    // Try pkexec install
    let pkexec = Command::new("pkexec")
        .args(["install", "-m", mode, &src_s, &dest_s])
        .status();
    if let Ok(st) = pkexec {
        if st.success() {
            return Ok(());
        }
    }

    // Try sudo -n install
    let sudo = Command::new("sudo")
        .args(["-n", "install", "-m", mode, &src_s, &dest_s])
        .status();
    if let Ok(st) = sudo {
        if st.success() {
            return Ok(());
        }
    }

    Err(format!(
        "no permission to write {}. Re-run update with sudo, or move the file manually:\n  sudo install -m {} {} {}",
        dest.display(), mode, src.display(), dest.display()
    ))
}

pub fn perform_update() -> Result<String, String> {
    let release = fetch_latest_release()?;
    let latest = normalize_version(&release.tag_name);
    let current = current_version().to_string();

    if !is_newer_version(&release.tag_name, &current) {
        return Ok(format!("Already up to date (v{current})."));
    }

    let kind = detect_install_kind();
    let asset = select_release_asset(&release, kind)
        .ok_or_else(|| format!("No compatible release asset found for {} (v{latest}).", kind.label()))?;

    let tmp_dir = std::env::temp_dir().join(format!("warp-ip-rotator-update-{}", std::process::id()));
    std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("failed to create temp dir: {e}"))?;

    let download_path = tmp_dir.join(&asset.name);
    download_to(&download_path, &asset.browser_download_url)?;

    let result = match kind {
        InstallKind::AppImage => {
            let appimage = std::env::var("APPIMAGE")
                .map_err(|_| "APPIMAGE env var not set; cannot update AppImage in-place.".to_string())?;
            let dest = std::path::PathBuf::from(appimage);
            make_executable(&download_path)?;
            install_file_with_privileges(&download_path, &dest, "755")?;
            format!("Updated AppImage to v{latest}. Restart the app to use the new version.")
        }
        InstallKind::Deb => {
            // Install deb system-wide. Prefer pkexec, then sudo -n.
            let deb_path = download_path.to_string_lossy().to_string();
            let pkexec = Command::new("pkexec").args(["dpkg", "-i", &deb_path]).status();
            let ok = match pkexec {
                Ok(s) if s.success() => true,
                _ => {
                    matches!(Command::new("sudo").args(["-n", "dpkg", "-i", &deb_path]).status(), Ok(s) if s.success())
                }
            };
            if !ok {
                return Err(format!(
                    "Downloaded v{latest} package but could not install it automatically.\nRun:\n  sudo dpkg -i {}",
                    download_path.display()
                ));
            }
            format!("Updated .deb package to v{latest}. Restart the app to use the new version.")
        }
        InstallKind::Standalone => {
            // Extract binary from tar.gz
            let extract_dir = tmp_dir.join("extract");
            std::fs::create_dir_all(&extract_dir).map_err(|e| format!("failed to create extract dir: {e}"))?;
            let out = Command::new("tar")
                .args(["-xzf"])
                .arg(&download_path)
                .arg("-C")
                .arg(&extract_dir)
                .output()
                .map_err(|e| format!("failed to run tar: {e}"))?;
            if !out.status.success() {
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Err(format!("failed to extract update: {stderr}"));
            }

            // Find the binary inside extracted folder.
            let mut found: Option<std::path::PathBuf> = None;
            let mut stack = vec![extract_dir.clone()];
            while let Some(dir) = stack.pop() {
                if let Ok(entries) = std::fs::read_dir(&dir) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if p.is_dir() {
                            stack.push(p);
                        } else if p.file_name().and_then(|n| n.to_str()) == Some("warp-ip-rotator") {
                            found = Some(p);
                            break;
                        }
                    }
                }
                if found.is_some() { break; }
            }
            let bin = found.ok_or_else(|| "updated archive did not contain warp-ip-rotator binary".to_string())?;
            make_executable(&bin)?;

            let exe = std::env::current_exe().map_err(|e| format!("cannot locate current executable: {e}"))?;
            install_file_with_privileges(&bin, &exe, "755")?;
            format!("Updated binary to v{latest}. Restart the app to use the new version.")
        }
    };

    let _ = std::fs::remove_dir_all(&tmp_dir);
    Ok(result)
}

