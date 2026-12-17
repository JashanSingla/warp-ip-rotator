use gpui::{
    div, prelude::*, px, rgb, rgba, size, App, Application, Bounds, Context, CursorStyle,
    FocusHandle, Focusable, FontWeight, KeyDownEvent, MouseButton, Render, Timer, Window,
    WindowBackgroundAppearance, WindowBounds, WindowOptions,
};
use std::process::Command;
use std::time::Duration;

const PROXY: &str = "http://127.0.0.1:40000";
const TRACE_URL: &str = "https://www.cloudflare.com/cdn-cgi/trace";
const MAX_ATTEMPTS: u32 = 15;

fn fetch_ip() -> Option<String> {
    let output = Command::new("curl")
        .args(["-s", "--max-time", "10", "--proxy", PROXY, TRACE_URL])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        if let Some(ip) = line.strip_prefix("ip=") {
            let ip = ip.trim().to_string();
            if !ip.is_empty() {
                return Some(ip);
            }
        }
    }
    None
}

fn run_warp_rotate(previous_ip: Option<String>) -> Result<String, String> {
    // Same logic as the .sh script, but without the outer interval delay.
    for _ in 1..=MAX_ATTEMPTS {
        let _ = Command::new("warp-cli").arg("disconnect").output();
        let _ = Command::new("warp-cli").arg("connect").output();
        std::thread::sleep(Duration::from_secs(1));

        let current = fetch_ip();
        match (&current, &previous_ip) {
            (Some(cur), Some(prev)) if cur != prev => return Ok(cur.clone()),
            (Some(cur), None) => return Ok(cur.clone()),
            (Some(_), Some(_)) => {
                // unchanged, retry
            }
            (None, _) => {
                // could not fetch, retry
            }
        }
    }
    fetch_ip().ok_or_else(|| "Failed to fetch IP after rotation attempts".to_string())
}

struct WarpWidget {
    current_ip: String,
    status: String,
    auto_rotate: bool,
    interval_input: String,
    interval_secs: u64,
    seconds_left: u64,
    is_changing: bool,
    input_focused: bool,
    focus_handle: FocusHandle,
}

impl WarpWidget {
    fn new(cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();

        // Initial IP fetch
        cx.spawn(async move |this, cx: &mut gpui::AsyncApp| {
            let ip = cx.background_spawn(async move { fetch_ip() }).await;
            let _ = this.update(cx, |this, cx| {
                this.current_ip = ip.unwrap_or_else(|| "Unavailable".to_string());
                cx.notify();
            });
        })
        .detach();

        // 1s tick for countdown
        cx.spawn(async move |this, cx: &mut gpui::AsyncApp| {
            loop {
                Timer::after(Duration::from_secs(1)).await;
                let ok = this
                    .update(cx, |this, cx| {
                        this.tick(cx);
                        cx.notify();
                    })
                    .is_ok();
                if !ok {
                    break;
                }
            }
        })
        .detach();

        Self {
            current_ip: "Checking...".to_string(),
            status: "Ready".to_string(),
            auto_rotate: false,
            interval_input: "180".to_string(),
            interval_secs: 180,
            seconds_left: 180,
            is_changing: false,
            input_focused: false,
            focus_handle,
        }
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.auto_rotate && !self.is_changing {
            if self.seconds_left == 0 {
                self.seconds_left = self.interval_secs.max(1);
                self.trigger_rotation(cx, true);
            } else {
                self.seconds_left = self.seconds_left.saturating_sub(1);
            }
        }
    }

    fn parsed_interval(&self) -> u64 {
        self.interval_input
            .trim()
            .parse::<u64>()
            .ok()
            .filter(|v| *v > 0)
            .unwrap_or(180)
    }

    fn sync_interval(&mut self) {
        let secs = self.parsed_interval();
        self.interval_secs = secs;
        if self.seconds_left == 0 || self.seconds_left > secs {
            self.seconds_left = secs;
        }
    }

    fn trigger_rotation(&mut self, cx: &mut Context<Self>, from_auto: bool) {
        if self.is_changing {
            return;
        }
        self.is_changing = true;
        self.status = if from_auto {
            "Auto-rotating...".to_string()
        } else {
            "Changing IP...".to_string()
        };

        let previous = self.current_ip.clone();
        let previous_opt: Option<String> =
            if previous == "Checking..." || previous == "Unavailable" || previous.is_empty() {
                None
            } else {
                Some(previous)
            };

        cx.spawn(async move |this, cx: &mut gpui::AsyncApp| {
            let result = cx
                .background_spawn(async move { run_warp_rotate(previous_opt) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(new_ip) => {
                        let changed = new_ip != this.current_ip;
                        this.current_ip = new_ip;
                        this.status = if changed {
                            "IP changed successfully".to_string()
                        } else {
                            "IP unchanged (kept current)".to_string()
                        };
                    }
                    Err(e) => {
                        this.status = e;
                    }
                }
                this.is_changing = false;
                if this.auto_rotate {
                    this.seconds_left = this.interval_secs.max(1);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn toggle_auto_rotate(&mut self, cx: &mut Context<Self>) {
        self.auto_rotate = !self.auto_rotate;
        if self.auto_rotate {
            self.sync_interval();
            self.seconds_left = self.interval_secs.max(1);
            self.status = format!("Auto-rotate ON (every {}s)", self.interval_secs);
            // Kick off an immediate rotation so the user gets action right away.
            self.trigger_rotation(cx, true);
        } else {
            self.status = "Auto-rotate OFF".to_string();
        }
        cx.notify();
    }

    fn refresh_ip(&mut self, cx: &mut Context<Self>) {
        if self.is_changing {
            return;
        }
        let status_prev = self.status.clone();
        self.status = "Refreshing IP...".to_string();
        cx.spawn(async move |this, cx: &mut gpui::AsyncApp| {
            let ip = cx.background_spawn(async move { fetch_ip() }).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(ip) = ip {
                    this.current_ip = ip;
                    this.status = "IP refreshed".to_string();
                } else {
                    this.current_ip = "Unavailable".to_string();
                    this.status = status_prev;
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn on_input_key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        match key {
            "backspace" => {
                self.interval_input.pop();
                if !self.interval_input.is_empty() {
                    self.sync_interval();
                }
                cx.notify();
            }
            "enter" => {
                if self.interval_input.trim().is_empty() {
                    self.interval_input = "180".to_string();
                }
                self.sync_interval();
                self.seconds_left = self.interval_secs;
                self.status = format!("Interval set to {}s", self.interval_secs);
                self.input_focused = false;
                cx.notify();
            }
            "escape" => {
                self.input_focused = false;
                cx.notify();
            }
            _ => {
                if key.len() == 1 {
                    let ch = key.chars().next().unwrap();
                    if ch.is_ascii_digit() && self.interval_input.len() < 5 {
                        if self.interval_input == "0" {
                            self.interval_input.clear();
                        }
                        self.interval_input.push(ch);
                        self.sync_interval();
                        cx.notify();
                    }
                }
            }
        }
    }

    fn format_seconds(secs: u64) -> String {
        let m = secs / 60;
        let s = secs % 60;
        if m > 0 {
            format!("{}m {:02}s", m, s)
        } else {
            format!("{}s", s)
        }
    }
}

impl Focusable for WarpWidget {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for WarpWidget {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ip = self.current_ip.clone();
        let status = self.status.clone();
        let auto_on = self.auto_rotate;
        let is_changing = self.is_changing;
        let seconds_left = self.seconds_left;
        let interval_display = if self.interval_input.is_empty() {
            "sec".to_string()
        } else {
            self.interval_input.clone()
        };

        let auto_bg = if auto_on { rgb(0x2f9e5f) } else { rgb(0x5a5f73) };
        let auto_hover = if auto_on { rgb(0x38b26c) } else { rgb(0x6a7088) };
        let auto_label = if auto_on { "Auto Rotate: ON" } else { "Auto Rotate: OFF" };

        let change_bg = if is_changing { rgb(0x3a3f52) } else { rgb(0x3a7bfd) };
        let change_hover = if is_changing { rgb(0x3a3f52) } else { rgb(0x4a8aff) };
        let change_label = if is_changing { "Changing..." } else { "Change IP" };

        let status_color = if status.contains("success") || status.contains("refreshed") {
            rgb(0x8be28b)
        } else if status.contains("fail") || status.contains("unchanged") || status.contains("Unavailable") {
            rgb(0xffb86b)
        } else {
            rgb(0xcfd6e6)
        };

        let timer_text = if auto_on {
            format!("Next change in {}", Self::format_seconds(seconds_left))
        } else {
            format!("Timer idle ({}s)", self.interval_secs)
        };

        let input_border = if self.input_focused { rgb(0x6ea8ff) } else { rgba(0xffffff33) };

        div()
            .id("root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                if this.input_focused {
                    this.on_input_key_down(event, cx);
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .p(px(14.))
            .gap(px(10.))
            .bg(rgba(0x141824dd))
            .text_color(rgb(0xf3f5f8))
            .rounded(px(18.))
            .border_1()
            .border_color(rgba(0xffffff2a))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xaeb8cc))
                            .child("WARP IP ROTATOR"),
                    )
                    .child(
                        div()
                            .id("refresh-ip")
                            .text_xs()
                            .px(px(8.))
                            .py(px(4.))
                            .rounded(px(8.))
                            .bg(rgba(0xffffff14))
                            .hover(|s| s.bg(rgba(0xffffff24)).cursor_pointer())
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _window, cx| {
                                this.refresh_ip(cx);
                            }))
                            .child("Refresh"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().text_xs().text_color(rgb(0x9aa6bf)).child("Current IPv6"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff))
                            .child(ip),
                    ),
            )
            .child(
                div()
                    .id("change-ip-btn")
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(34.))
                    .rounded(px(10.))
                    .bg(change_bg)
                    .hover(|s| s.bg(change_hover).cursor_pointer())
                    .cursor(CursorStyle::PointingHand)
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _window, cx| {
                        this.trigger_rotation(cx, false);
                    }))
                    .child(change_label),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("auto-rotate-btn")
                            .flex()
                            .items_center()
                            .justify_center()
                            .px(px(12.))
                            .h(px(32.))
                            .rounded(px(10.))
                            .bg(auto_bg)
                            .hover(|s| s.bg(auto_hover).cursor_pointer())
                            .cursor(CursorStyle::PointingHand)
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _window, cx| {
                                this.toggle_auto_rotate(cx);
                            }))
                            .child(auto_label),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(div().text_xs().text_color(rgb(0xaab4c8)).child("every"))
                            .child(
                                div()
                                    .id("interval-input")
                                    .flex()
                                    .items_center()
                                    .w(px(72.))
                                    .h(px(30.))
                                    .px(px(8.))
                                    .rounded(px(8.))
                                    .bg(rgba(0x00000055))
                                    .border_1()
                                    .border_color(input_border)
                                    .cursor(CursorStyle::IBeam)
                                    .on_mouse_up(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                        this.input_focused = true;
                                        this.focus_handle.focus(window);
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(if self.interval_input.is_empty() {
                                                rgb(0x7f889a)
                                            } else {
                                                rgb(0xf3f5f8)
                                            })
                                            .child(interval_display),
                                    ),
                            )
                            .child(div().text_xs().text_color(rgb(0xaab4c8)).child("sec")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(div().text_xs().text_color(rgb(0x9fd0ff)).child(timer_text))
                    .child(div().text_xs().text_color(status_color).child(status)),
            )
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(360.), px(220.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                window_min_size: Some(size(px(340.), px(210.))),
                is_resizable: false,
                window_background: WindowBackgroundAppearance::Transparent,
                app_id: Some("warp-ip-rotator".to_string()),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("WARP IP Rotator");
                let view = cx.new(|cx| WarpWidget::new(cx));
                let focus = view.focus_handle(cx);
                window.focus(&focus);
                view
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
