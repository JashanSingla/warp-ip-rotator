use crate::core::{self, Config};
use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, MouseEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Gauge, Paragraph, Wrap};
use std::io::{self, stdout};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone)]
enum Msg {
    Refreshed {
        ip: String,
        warp: String,
        status: String,
    },
    Rotated {
        ip: String,
        warp: String,
        status: String,
    },
    Error(String),
    UpdateDone(String),
    UpdateError(String),
    ActionDone(String),
    ActionError(String),
}

struct AppState {
    config: Config,
    ip: String,
    warp: String,
    status: String,
    message: String,
    auto_on: bool,
    interval_secs: u64,
    seconds_left: u64,
    interval_input: String,
    is_changing: bool,
    is_updating: bool,
    is_installing_warp: bool,
    is_enabling_warp: bool,
    should_quit: bool,
    help_area: Rect,
}

impl AppState {
    fn new() -> Self {
        let config = core::load_config();
        let interval = config.interval_secs.max(1);
        Self {
            config,
            ip: "Loading...".to_string(),
            warp: "Checking...".to_string(),
            status: "Ready".to_string(),
            message: "Keys: c change | a auto | r refresh | u update | e enable WARP | i install WARP | type seconds + s save | ? help | q quit".to_string(),
            auto_on: false,
            interval_secs: interval,
            seconds_left: interval,
            interval_input: interval.to_string(),
            is_changing: false,
            is_updating: false,
            is_installing_warp: false,
            is_enabling_warp: false,
            should_quit: false,
            help_area: Rect::default(),
        }
    }
}

pub fn run() -> Result<(), String> {
    enable_raw_mode().map_err(|e| format!("failed to enable raw mode: {e}"))?;
    let mut out = stdout();
    execute!(out, EnterAlternateScreen, EnableMouseCapture)
        .map_err(|e| format!("failed to enter alt screen: {e}"))?;
    let backend = CrosstermBackend::new(out);
    let mut terminal = Terminal::new(backend).map_err(|e| format!("failed to create terminal: {e}"))?;

    let result = run_loop(&mut terminal);

    let _ = disable_raw_mode();
    let _ = execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture);
    let _ = terminal.show_cursor();
    result
}

fn run_loop(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<(), String> {
    let (tx, rx) = mpsc::channel::<Msg>();
    let mut app = AppState::new();
    let tick_rate = Duration::from_millis(200);
    let mut last_draw = Instant::now();
    let mut last_second = Instant::now();

    // Initial refresh
    spawn_refresh(tx.clone(), app.config.proxy.clone());

    loop {
        if last_draw.elapsed() >= tick_rate {
            terminal
                .draw(|f| ui(f, &mut app))
                .map_err(|e| format!("draw failed: {e}"))?;
            last_draw = Instant::now();
        }

        // Drain async messages
        while let Ok(msg) = rx.try_recv() {
            match msg {
                Msg::Refreshed { ip, warp, status } => {
                    if !app.is_changing {
                        app.status = status;
                    }
                    app.ip = ip.clone();
                    app.warp = warp;
                    // also persist lightweight state
                    let mut st = core::load_state();
                    st.current_ip = Some(ip);
                    st.last_status = Some(app.status.clone());
                    st.updated_at_unix = Some(core::now_unix());
                    let _ = core::save_state(&st);
                }
                Msg::Rotated { ip, warp, status } => {
                    app.ip = ip.clone();
                    app.warp = warp;
                    app.status = status.clone();
                    app.is_changing = false;
                    app.message = status.clone();
                    if app.auto_on {
                        app.seconds_left = app.interval_secs.max(1);
                    }
                    let mut st = core::load_state();
                    st.pid = Some(std::process::id());
                    st.mode = Some("tui".to_string());
                    st.running = app.auto_on;
                    st.interval_secs = Some(app.interval_secs);
                    st.seconds_left = Some(app.seconds_left);
                    st.current_ip = Some(ip);
                    st.last_status = Some(status);
                    st.updated_at_unix = Some(core::now_unix());
                    let _ = core::save_state(&st);
                }
                Msg::Error(e) => {
                    app.is_changing = false;
                    app.status = format!("Error: {e}");
                    app.message = app.status.clone();
                    if app.auto_on {
                        app.seconds_left = app.interval_secs.max(1);
                    }
                }
                Msg::UpdateDone(msg) => {
                    app.is_updating = false;
                    app.status = "Update complete".to_string();
                    app.message = msg;
                }
                Msg::UpdateError(e) => {
                    app.is_updating = false;
                    app.status = format!("Update failed: {e}");
                    app.message = app.status.clone();
                }
                Msg::ActionDone(msg) => {
                    app.is_installing_warp = false;
                    app.is_enabling_warp = false;
                    app.status = "Done".to_string();
                    app.message = msg;
                    app.warp = core::warp_status();
                }
                Msg::ActionError(e) => {
                    app.is_installing_warp = false;
                    app.is_enabling_warp = false;
                    app.status = "Action failed".to_string();
                    app.message = e;
                    app.warp = core::warp_status();
                }
            }
        }

        // 1-second countdown tick
        if last_second.elapsed() >= Duration::from_secs(1) {
            last_second = Instant::now();
            if app.auto_on && !app.is_changing && !app.is_updating && !app.is_installing_warp && !app.is_enabling_warp {
                if app.seconds_left == 0 {
                    app.seconds_left = app.interval_secs.max(1);
                    start_rotation(&mut app, tx.clone(), true);
                } else {
                    app.seconds_left = app.seconds_left.saturating_sub(1);
                }
            }
        }

        // Input
        let timeout = Duration::from_millis(50);
        if event::poll(timeout).map_err(|e| format!("event poll failed: {e}"))? {
            match event::read().map_err(|e| format!("event read failed: {e}"))? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => {
                            app.should_quit = true;
                        }
                        KeyCode::Char('r') => {
                            if !app.is_changing && !app.is_updating && !app.is_installing_warp && !app.is_enabling_warp {
                                app.status = "Refreshing...".to_string();
                                spawn_refresh(tx.clone(), app.config.proxy.clone());
                            }
                        }
                        KeyCode::Char('c') => {
                            if !app.is_changing && !app.is_updating && !app.is_installing_warp && !app.is_enabling_warp {
                                start_rotation(&mut app, tx.clone(), false);
                            }
                        }
                        KeyCode::Char('u') => {
                            if !app.is_updating && !app.is_installing_warp && !app.is_enabling_warp {
                                start_update(&mut app, tx.clone());
                            }
                        }
                        KeyCode::Char('e') => {
                            if !app.is_updating && !app.is_changing && !app.is_installing_warp && !app.is_enabling_warp {
                                start_enable_warp(&mut app, tx.clone());
                            }
                        }
                        KeyCode::Char('i') => {
                            if !app.is_updating && !app.is_changing && !app.is_installing_warp && !app.is_enabling_warp {
                                start_install_warp(&mut app, tx.clone());
                            }
                        }
                        KeyCode::Char('a') => {
                            app.auto_on = !app.auto_on;
                            if app.auto_on {
                                // apply interval input if valid
                                if let Some(v) = parse_interval(&app.interval_input) {
                                    app.interval_secs = v;
                                }
                                app.seconds_left = app.interval_secs.max(1);
                                app.status = format!("Auto rotate ON (every {}s)", app.interval_secs);
                                app.message = "Auto rotate enabled".to_string();
                                // Immediate rotation on enable (same as GUI behavior)
                                start_rotation(&mut app, tx.clone(), true);
                            } else {
                                app.status = "Auto rotate OFF".to_string();
                                app.message = "Auto rotate disabled".to_string();
                                let mut st = core::load_state();
                                st.running = false;
                                st.mode = Some("tui".to_string());
                                st.pid = Some(std::process::id());
                                st.updated_at_unix = Some(core::now_unix());
                                let _ = core::save_state(&st);
                            }
                        }
                        KeyCode::Char('s') => {
                            if let Some(v) = parse_interval(&app.interval_input) {
                                app.interval_secs = v;
                                if app.seconds_left == 0 || app.seconds_left > v {
                                    app.seconds_left = v;
                                }
                                app.config.interval_secs = v;
                                let _ = core::save_config(&app.config);
                                app.message = format!("Interval saved: {v}s");
                            } else {
                                app.message = "Invalid interval (use digits > 0)".to_string();
                            }
                        }
                        KeyCode::Backspace => {
                            app.interval_input.pop();
                        }
                        KeyCode::Char(ch) if ch.is_ascii_digit() => {
                            if app.interval_input.len() < 6 {
                                if app.interval_input == "0" {
                                    app.interval_input.clear();
                                }
                                app.interval_input.push(ch);
                            }
                        }
                        KeyCode::Enter => {
                            if let Some(v) = parse_interval(&app.interval_input) {
                                app.interval_secs = v;
                                app.seconds_left = v;
                                app.message = format!("Interval set to {v}s (press 's' to save)");
                            } else {
                                app.message = "Invalid interval".to_string();
                            }
                        }
                        KeyCode::Char('?') => {
                            app.message = "c=change  a=auto  r=refresh  u=update  e=enable WARP  i=install WARP  Enter=apply interval  s=save  q=quit".to_string();
                        }
                        _ => {}
                    }
                }
                Event::Mouse(m) => {
                    if let MouseEventKind::Moved = m.kind {
                        let msg = hover_message(&app, m.column, m.row);
                        if let Some(msg) = msg {
                            app.message = msg.to_string();
                        }
                    }
                }
                _ => {}
            }
        }

        if app.should_quit {
            // Mark tui state as not running
            let mut st = core::load_state();
            if st.mode.as_deref() == Some("tui") {
                st.running = false;
                st.updated_at_unix = Some(core::now_unix());
                let _ = core::save_state(&st);
            }
            break;
        }
    }

    Ok(())
}

fn parse_interval(s: &str) -> Option<u64> {
    s.trim().parse::<u64>().ok().filter(|v| *v > 0)
}

fn spawn_refresh(tx: mpsc::Sender<Msg>, proxy: String) {
    thread::spawn(move || {
        let ip = core::fetch_ip(&proxy).unwrap_or_else(|_| "Unavailable".to_string());
        let warp = core::warp_status();
        let _ = tx.send(Msg::Refreshed {
            ip,
            warp,
            status: "Ready".to_string(),
        });
    });
}

fn start_update(app: &mut AppState, tx: mpsc::Sender<Msg>) {
    if app.is_updating || app.is_installing_warp || app.is_enabling_warp {
        return;
    }
    app.is_updating = true;
    app.status = "Checking for updates...".to_string();
    app.message = "Checking latest GitHub release...".to_string();
    thread::spawn(move || {
        match core::perform_update() {
            Ok(msg) => {
                let _ = tx.send(Msg::UpdateDone(msg));
            }
            Err(e) => {
                let _ = tx.send(Msg::UpdateError(e));
            }
        }
    });
}

fn start_enable_warp(app: &mut AppState, tx: mpsc::Sender<Msg>) {
    if app.is_updating || app.is_changing || app.is_installing_warp || app.is_enabling_warp {
        return;
    }
    app.is_enabling_warp = true;
    app.status = "Enabling WARP service...".to_string();
    app.message = "Running: systemctl enable --now warp-svc".to_string();
    thread::spawn(move || {
        match core::enable_warp_service() {
            Ok(msg) => { let _ = tx.send(Msg::ActionDone(msg)); }
            Err(e) => { let _ = tx.send(Msg::ActionError(e)); }
        }
    });
}

fn start_install_warp(app: &mut AppState, tx: mpsc::Sender<Msg>) {
    if app.is_updating || app.is_changing || app.is_installing_warp || app.is_enabling_warp {
        return;
    }
    app.is_installing_warp = true;
    app.status = "Installing Cloudflare WARP...".to_string();
    app.message = "Installing WARP (admin prompt may appear)...".to_string();
    thread::spawn(move || {
        match core::install_warp() {
            Ok(msg) => { let _ = tx.send(Msg::ActionDone(msg)); }
            Err(e) => { let _ = tx.send(Msg::ActionError(e)); }
        }
    });
}

fn start_rotation(app: &mut AppState, tx: mpsc::Sender<Msg>, from_auto: bool) {
    if app.is_changing || app.is_updating || app.is_installing_warp || app.is_enabling_warp {
        return;
    }
    app.is_changing = true;
    app.status = if from_auto {
        "Auto-rotating...".to_string()
    } else {
        "Changing IP...".to_string()
    };
    app.message = app.status.clone();

    let proxy = app.config.proxy.clone();
    let prev = app.ip.clone();
    let prev_opt = if prev == "Loading..." || prev == "Unavailable" || prev.is_empty() {
        None
    } else {
        Some(prev)
    };

    thread::spawn(move || {
        match core::rotate_ip(&proxy, prev_opt.as_deref()) {
            Ok(new_ip) => {
                let changed = prev_opt.as_ref().map(|p| p != &new_ip).unwrap_or(true);
                let status = if changed {
                    "IP changed successfully".to_string()
                } else {
                    "IP unchanged (kept current)".to_string()
                };
                let _ = tx.send(Msg::Rotated {
                    ip: new_ip,
                    warp: core::warp_status(),
                    status,
                });
            }
            Err(e) => {
                let _ = tx.send(Msg::Error(e));
            }
        }
    });
}

fn hover_message(_app: &AppState, col: u16, row: u16) -> Option<&'static str> {
    // Help panel is rendered last and sits at bottom; use row-based hints (stable with wrapping).
    // Map by visible control lines in the help panel.
    let h = _app.help_area;
    if h.width == 0 || h.height == 0 || row < h.y || row >= h.y + h.height || col < h.x || col >= h.x + h.width {
        return None;
    }
    let rel = row.saturating_sub(h.y + 1); // inside border
    match rel {
        0 => Some("Change IP now (runs WARP rotate once)"),
        1 => Some("Toggle auto-rotate (rotates immediately when enabled)"),
        2 => Some("Refresh current IP and WARP status"),
        3 => Some("Check and install latest app update"),
        4 => Some("Enable and start warp-svc (systemctl enable --now warp-svc)"),
        5 => Some("Install Cloudflare WARP, register, and configure proxy 127.0.0.1:40000"),
        6 => Some("Type interval seconds, Enter to apply, s to save config"),
        7 => Some("Quit the TUI dashboard"),
        _ => None,
    }
}

fn ui(f: &mut Frame, app: &mut AppState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(5),
            Constraint::Length(5),
            Constraint::Length(5),
            Constraint::Min(3),
        ])
        .split(f.area());

    let title = Paragraph::new("WARP IP Rotator  •  interactive dashboard")
        .style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
        .block(Block::default().borders(Borders::ALL).title(" warp-ip-rotator "));
    f.render_widget(title, chunks[0]);

    let status_style = if app.status.contains("success") || app.status.contains("Ready") {
        Style::default().fg(Color::Green)
    } else if app.status.contains("Error") || app.status.contains("failed") {
        Style::default().fg(Color::Red)
    } else {
        Style::default().fg(Color::Yellow)
    };

    let info = Paragraph::new(vec![
        Line::from(vec![Span::styled("Current IPv6: ", Style::default().fg(Color::Gray)), Span::styled(&app.ip, Style::default().fg(Color::White).add_modifier(Modifier::BOLD))]),
        Line::from(vec![Span::styled("WARP status:  ", Style::default().fg(Color::Gray)), Span::raw(&app.warp)]),
        Line::from(vec![Span::styled("Status:       ", Style::default().fg(Color::Gray)), Span::styled(&app.status, status_style)]),
    ])
    .block(Block::default().borders(Borders::ALL).title(" Status "));
    f.render_widget(info, chunks[1]);

    let auto_label = if app.auto_on { "ON" } else { "OFF" };
    let auto_color = if app.auto_on { Color::Green } else { Color::DarkGray };
    let countdown = if app.auto_on {
        format!("Next change in {}", core::format_seconds(app.seconds_left))
    } else {
        format!("Timer idle ({}s configured)", app.interval_secs)
    };
    let controls = Paragraph::new(vec![
        Line::from(vec![
            Span::styled("Auto rotate: ", Style::default().fg(Color::Gray)),
            Span::styled(auto_label, Style::default().fg(auto_color).add_modifier(Modifier::BOLD)),
            Span::raw("    "),
            Span::styled("Interval: ", Style::default().fg(Color::Gray)),
            Span::styled(format!("{}s", app.interval_input), Style::default().fg(Color::Cyan)),
            Span::raw("  (type digits, Enter apply, s save)"),
        ]),
        Line::from(vec![Span::styled("Countdown:   ", Style::default().fg(Color::Gray)), Span::styled(countdown, Style::default().fg(Color::Magenta))]),
        Line::from(vec![Span::styled("Busy:        ", Style::default().fg(Color::Gray)), Span::raw(
            if app.is_changing { "rotating" }
            else if app.is_updating { "updating" }
            else if app.is_installing_warp { "installing WARP" }
            else if app.is_enabling_warp { "enabling WARP" }
            else { "no" }
        )]),
    ])
    .block(Block::default().borders(Borders::ALL).title(" Auto Rotation "));
    f.render_widget(controls, chunks[2]);

    let progress = if app.auto_on && app.interval_secs > 0 {
        let done = app.interval_secs.saturating_sub(app.seconds_left);
        (done as f64 / app.interval_secs as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let gauge = Gauge::default()
        .block(Block::default().borders(Borders::ALL).title(" Countdown "))
        .gauge_style(Style::default().fg(if app.auto_on { Color::Green } else { Color::DarkGray }))
        .ratio(progress)
        .label(if app.auto_on {
            format!("{} / {}s", app.interval_secs.saturating_sub(app.seconds_left), app.interval_secs)
        } else {
            "auto rotate off".to_string()
        });
    f.render_widget(gauge, chunks[3]);

    let help = Paragraph::new(vec![
        Line::from("c  Change IP now"),
        Line::from("a  Toggle auto-rotate (immediate rotation when turned on)"),
        Line::from("r  Refresh current IP / WARP status"),
        Line::from("u  Check & install latest update (GitHub release)"),
        Line::from("e  Enable WARP service (systemctl enable --now warp-svc)"),
        Line::from("i  Install Cloudflare WARP + configure proxy (127.0.0.1:40000)"),
        Line::from("0-9 + Enter  Set interval seconds   |   s  Save interval to config"),
        Line::from("q / Esc  Quit"),
        Line::from(""),
        Line::from(vec![Span::styled("Message: ", Style::default().fg(Color::Gray)), Span::raw(&app.message)]),
    ])
    .wrap(Wrap { trim: true })
    .block(Block::default().borders(Borders::ALL).title(" Controls (hover a line for details) "));
    app.help_area = chunks[4];
    f.render_widget(help, chunks[4]);
}
