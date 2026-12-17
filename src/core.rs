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

