use crate::core::{self, Config};
use crate::tui;
use clap::{Args, Parser, Subcommand};
use std::io::{self, Write};
use std::process;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Parser, Debug)]
#[command(
    name = "warp-ip-rotator",
    version,
    about = "Rotate Cloudflare WARP egress IP (GUI, TUI, and CLI)",
    long_about = "Warp IP Rotator\n\nRun with no arguments to open the interactive TUI dashboard.\nUse subcommands for scriptable CLI operations."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<CommandKind>,
}

#[derive(Subcommand, Debug)]
pub enum CommandKind {
    /// Open interactive terminal dashboard (default)
    Dashboard,
    /// Open the GPUI desktop widget
    Gui,
    /// Show current IPv6 and connection status
    Status,
    /// Fetch and display the current public IPv6
    Refresh,
    /// Perform one IP rotation now
    Change,
    /// Rotate automatically on an interval
    Auto(AutoArgs),
    /// Stop an active auto-rotation process
    Stop,
    /// View or modify configuration
    Config(ConfigArgs),
    /// Check for updates and install the latest release
    Update(UpdateArgs),
    /// Enable and start the WARP system service (warp-svc)
    EnableWarp,
    /// Install Cloudflare WARP and configure local proxy mode (127.0.0.1:40000)
    InstallWarp,
}

#[derive(Args, Debug)]
pub struct UpdateArgs {
    /// Only check whether an update is available (do not install)
    #[arg(long)]
    pub check: bool,
}

#[derive(Args, Debug)]
pub struct AutoArgs {
    /// Rotation interval in seconds
    #[arg(long, short = 'i')]
    pub interval: Option<u64>,
    /// Number of rotations to perform (default: unlimited)
    #[arg(long, short = 'n')]
    pub count: Option<u64>,
    /// Run quietly (less countdown output)
    #[arg(long, short = 'q')]
    pub quiet: bool,
}

#[derive(Args, Debug)]
pub struct ConfigArgs {
    /// Show current config (default when no setters are provided)
    #[arg(long)]
    pub show: bool,
    /// Set default proxy URL
    #[arg(long)]
    pub proxy: Option<String>,
    /// Set default auto-rotation interval in seconds
    #[arg(long)]
    pub interval: Option<u64>,
    /// Reset config to defaults
    #[arg(long)]
    pub reset: bool,
}

pub fn run() -> Result<(), String> {
    let cli = Cli::parse();
    match cli.command.unwrap_or(CommandKind::Dashboard) {
        CommandKind::Dashboard => tui::run(),
        CommandKind::Gui => run_gui(),
        CommandKind::Status => cmd_status(),
        CommandKind::Refresh => cmd_refresh(),
        CommandKind::Change => cmd_change(),
        CommandKind::Auto(args) => cmd_auto(args),
        CommandKind::Stop => cmd_stop(),
        CommandKind::Config(args) => cmd_config(args),
        CommandKind::Update(args) => cmd_update(args),
        CommandKind::EnableWarp => cmd_enable_warp(),
        CommandKind::InstallWarp => cmd_install_warp(),
    }
}

fn run_gui() -> Result<(), String> {
    #[cfg(feature = "gui")]
    {
        crate::gui::run();
        Ok(())
    }
    #[cfg(not(feature = "gui"))]
    {
        Err("This binary was built without GUI support. Rebuild with --features gui (default).".to_string())
    }
}

fn print_kv(label: &str, value: &str) {
    println!("{:<16} {}", format!("{label}:"), value);
}

fn cmd_status() -> Result<(), String> {
    let config = core::load_config();
    let state = core::load_state();
    let ip = core::fetch_ip(&config.proxy).unwrap_or_else(|_| "Unavailable".to_string());
    let warp = core::warp_status();

    println!("WARP IP Rotator - Status");
    println!("{}", "-".repeat(60));
    print_kv("Current IPv6", &ip);
    print_kv("WARP", &warp);
    print_kv("Proxy", &config.proxy);
    print_kv("Default interval", &format!("{}s", config.interval_secs));

    let auto_status = if state.running {
        let pid = state
            .pid
            .map(|p| p.to_string())
            .unwrap_or_else(|| "?".to_string());
        let mode = state.mode.unwrap_or_else(|| "auto".to_string());
        let left = state
            .seconds_left
            .map(core::format_seconds)
            .unwrap_or_else(|| "-".to_string());
        format!("running (pid {pid}, mode {mode}, next in {left})")
    } else {
        "not running".to_string()
    };
    print_kv("Auto rotate", &auto_status);

    if let Some(last) = state.last_status {
        print_kv("Last status", &last);
    }
    if let Some(ts) = state.updated_at_unix {
        print_kv("State updated", &format!("{ts} (unix)"));
    }
    Ok(())
}

fn cmd_refresh() -> Result<(), String> {
    let config = core::load_config();
    match core::fetch_ip(&config.proxy) {
        Ok(ip) => {
            println!("{ip}");
            let mut state = core::load_state();
            state.current_ip = Some(ip);
            state.last_status = Some("Refreshed IP".to_string());
            state.updated_at_unix = Some(core::now_unix());
            let _ = core::save_state(&state);
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn cmd_change() -> Result<(), String> {
    let config = core::load_config();
    println!("WARP IP Rotator - Change IP");
    println!("{}", "-".repeat(60));

    let previous = core::fetch_ip(&config.proxy).ok();
    match &previous {
        Some(ip) => print_kv("Current IPv6", ip),
        None => print_kv("Current IPv6", "Unavailable"),
    }
    println!(
        "Rotating WARP connection (up to {} attempts)...",
        core::MAX_ATTEMPTS
    );
    io::stdout().flush().ok();

    match core::rotate_ip(&config.proxy, previous.as_deref()) {
        Ok(new_ip) => {
            let changed = previous.as_ref().map(|p| p != &new_ip).unwrap_or(true);
            print_kv("New IPv6", &new_ip);
            if changed {
                println!("Result:           IP changed successfully");
            } else {
                println!("Result:           IP unchanged (kept current)");
            }

            let mut state = core::load_state();
            state.current_ip = Some(new_ip);
            state.last_status = Some(if changed {
                "IP changed successfully".to_string()
            } else {
                "IP unchanged (kept current)".to_string()
            });
            state.updated_at_unix = Some(core::now_unix());
            let _ = core::save_state(&state);
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn cmd_auto(args: AutoArgs) -> Result<(), String> {
    let config = core::load_config();
    let interval = args.interval.unwrap_or(config.interval_secs).max(1);

    // If another auto process is running, refuse.
    let existing = core::load_state();
    if existing.running {
        if let Some(pid) = existing.pid {
            if core::is_pid_running(pid) && pid != process::id() {
                return Err(format!(
                    "Auto-rotate is already running (pid {pid}). Use `warp-ip-rotator stop` first."
                ));
            }
        }
    }

    let running = Arc::new(AtomicBool::new(true));
    let r = running.clone();
    ctrlc::set_handler(move || {
        r.store(false, Ordering::SeqCst);
    })
    .map_err(|e| format!("failed to install signal handler: {e}"))?;

    println!("WARP IP Rotator - Auto Rotate");
    println!("{}", "-".repeat(60));
    print_kv("Interval", &format!("{interval}s"));
    print_kv(
        "Count",
        &args
            .count
            .map(|c| c.to_string())
            .unwrap_or_else(|| "unlimited".to_string()),
    );
    print_kv("Proxy", &config.proxy);
    println!("Press Ctrl+C to stop.");
    println!();

    let mut rotations_done: u64 = 0;
    let mut next_due_in = 0u64; // rotate immediately on start
    let mut current_ip = core::fetch_ip(&config.proxy).ok();

    save_auto_state(
        &current_ip,
        interval,
        next_due_in,
        true,
        Some("Auto-rotate started".to_string()),
    );

    while running.load(Ordering::SeqCst) {
        if next_due_in == 0 {
            let prev = current_ip.clone();
            if !args.quiet {
                println!("[{}] Rotating...", now_hms());
                io::stdout().flush().ok();
            }
            let result = core::rotate_ip(&config.proxy, prev.as_deref());
            match result {
                Ok(new_ip) => {
                    let changed = prev.as_ref().map(|p| p != &new_ip).unwrap_or(true);
                    if changed {
                        println!("[{}] IP changed: {}", now_hms(), new_ip);
                    } else {
                        println!("[{}] IP unchanged: {}", now_hms(), new_ip);
                    }
                    current_ip = Some(new_ip.clone());
                    rotations_done += 1;
                    save_auto_state(
                        &current_ip,
                        interval,
                        interval,
                        true,
                        Some(if changed {
                            "IP changed successfully".into()
                        } else {
                            "IP unchanged (kept current)".into()
                        }),
                    );
                }
                Err(e) => {
                    println!("[{}] Rotation failed: {}", now_hms(), e);
                    save_auto_state(
                        &current_ip,
                        interval,
                        interval,
                        true,
                        Some(format!("Rotation failed: {e}")),
                    );
                }
            }

            if let Some(max) = args.count {
                if rotations_done >= max {
                    println!();
                    println!("Completed {rotations_done}/{max} rotations.");
                    break;
                }
            }

            next_due_in = interval;
        } else {
            save_auto_state(&current_ip, interval, next_due_in, true, None);
            if !args.quiet {
                print!(
                    "\r[{}] Next rotation in {}     ",
                    now_hms(),
                    core::format_seconds(next_due_in)
                );
                io::stdout().flush().ok();
            }
            sleep_one_second(&running);
            if !running.load(Ordering::SeqCst) {
                break;
            }
            next_due_in = next_due_in.saturating_sub(1);
            if !args.quiet && next_due_in == 0 {
                print!("\r{}\r", " ".repeat(72));
                io::stdout().flush().ok();
            }
        }
    }

    save_auto_state(
        &current_ip,
        interval,
        0,
        false,
        Some("Auto-rotate stopped".to_string()),
    );
    println!();
    println!("Auto-rotate stopped.");
    Ok(())
}

fn save_auto_state(
    current_ip: &Option<String>,
    interval: u64,
    seconds_left: u64,
    running: bool,
    status: Option<String>,
) {
    let mut state = core::load_state();
    state.pid = Some(process::id());
    state.mode = Some("auto".to_string());
    state.running = running;
    state.interval_secs = Some(interval);
    state.seconds_left = Some(seconds_left);
    if let Some(ip) = current_ip {
        state.current_ip = Some(ip.clone());
    }
    if let Some(s) = status {
        state.last_status = Some(s);
    }
    state.updated_at_unix = Some(core::now_unix());
    let _ = core::save_state(&state);
}

fn sleep_one_second(running: &Arc<AtomicBool>) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(1) {
        if !running.load(Ordering::SeqCst) {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn now_hms() -> String {
    let secs = core::now_unix() % 86_400;
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02} UTC")
}

fn cmd_stop() -> Result<(), String> {
    match core::stop_running_process()? {
        Some(pid) => {
            println!("Stopped auto-rotate process (pid {pid}).");
            Ok(())
        }
        None => {
            println!("No active auto-rotate process found.");
            Ok(())
        }
    }
}

fn cmd_enable_warp() -> Result<(), String> {
    println!("WARP IP Rotator - Enable WARP");
    println!("{}", "-".repeat(60));
    let msg = core::enable_warp_service()?;
    println!("{msg}");
    Ok(())
}

fn cmd_install_warp() -> Result<(), String> {
    println!("WARP IP Rotator - Install WARP");
    println!("{}", "-".repeat(60));
    println!("Installing Cloudflare WARP (may prompt for admin password)...");
    let msg = core::install_warp()?;
    println!("{msg}");
    Ok(())
}

fn cmd_update(args: UpdateArgs) -> Result<(), String> {
    let current = core::current_version().to_string();
    let kind = core::detect_install_kind();
    println!("WARP IP Rotator - Update");
    println!("{}", "-".repeat(60));
    print_kv("Current version", &format!("v{current}"));
    print_kv("Install type", kind.label());

    let release = core::fetch_latest_release()?;
    let latest = core::normalize_version(&release.tag_name);
    print_kv("Latest version", &format!("v{latest}"));

    if !core::is_newer_version(&release.tag_name, &current) {
        println!("Status:           Already up to date.");
        return Ok(());
    }

    if args.check {
        println!("Status:           Update available.");
        if let Some(url) = release.html_url {
            print_kv("Release", &url);
        }
        return Ok(());
    }

    println!("Status:           Update available. Downloading and installing...");
    let msg = core::perform_update()?;
    println!();
    println!("{msg}");
    Ok(())
}

fn cmd_config(args: ConfigArgs) -> Result<(), String> {
    let mut config = core::load_config();
    let mut changed = false;

    if args.reset {
        config = Config::default();
        changed = true;
    }
    if let Some(proxy) = args.proxy {
        config.proxy = proxy;
        changed = true;
    }
    if let Some(interval) = args.interval {
        config.interval_secs = interval.max(1);
        changed = true;
    }

    if changed {
        core::save_config(&config).map_err(|e| format!("failed to save config: {e}"))?;
        println!("Configuration saved to {}", core::config_path().display());
    }

    if args.show || !changed {
        // Always show config after changes too (useful feedback).
    }

    println!("WARP IP Rotator - Config");
    println!("{}", "-".repeat(60));
    print_kv("Proxy", &config.proxy);
    print_kv("Interval", &format!("{}s", config.interval_secs));
    print_kv("Config file", &core::config_path().display().to_string());
    print_kv("State file", &core::state_path().display().to_string());
    Ok(())
}
