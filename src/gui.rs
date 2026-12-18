use gpui::{
    div, prelude::*, px, relative, rgba, size, App, Application, Bounds, ClipboardItem, Context,
    CursorStyle, FocusHandle, Focusable, FontWeight, KeyDownEvent, MouseButton, Render, Timer,
    Window, WindowBackgroundAppearance, WindowBounds, WindowOptions,
};
use std::time::Duration;

use crate::core;


// Monochrome glass tokens (mapped from newglassUI.html), tuned for readability.
fn window_fill() -> gpui::Rgba { rgba(0x10131acc) } // darker translucent base for contrast
fn panel_fill() -> gpui::Rgba { rgba(0xffffff1f) } // ~12%
fn fill() -> gpui::Rgba { rgba(0xffffff1a) } // ~10%
fn fill_hover() -> gpui::Rgba { rgba(0xffffff2e) } // ~18%
fn fill_active() -> gpui::Rgba { rgba(0xffffff40) } // ~25%
fn stroke() -> gpui::Rgba { rgba(0xffffff3d) } // ~24%
fn stroke_hi() -> gpui::Rgba { rgba(0xffffff73) } // top highlight
fn text_1() -> gpui::Rgba { rgba(0xfffffff5) } // ~96%
fn text_2() -> gpui::Rgba { rgba(0xffffffb8) } // ~72%
fn text_3() -> gpui::Rgba { rgba(0xffffff80) } // ~50%

struct WarpWidget {
    current_ip: String,
    status: String,
    auto_rotate: bool,
    interval_input: String,
    interval_secs: u64,
    seconds_left: u64,
    is_changing: bool,
    is_updating: bool,
    is_installing_warp: bool,
    is_enabling_warp: bool,
    input_focused: bool,
    focus_handle: FocusHandle,
}

impl WarpWidget {
    fn new(cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let config = core::load_config();
        let proxy = config.proxy.clone();

        // Initial IP fetch
        cx.spawn(async move |this, cx: &mut gpui::AsyncApp| {
            let proxy_clone = proxy.clone();
            let ip = cx
                .background_spawn(async move { core::fetch_ip(&proxy_clone).ok() })
                .await;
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

        let interval = config.interval_secs.max(1);
        Self {
            current_ip: "Checking...".to_string(),
            status: "Idle".to_string(),
            auto_rotate: false,
            interval_input: interval.to_string(),
            interval_secs: interval,
            seconds_left: interval,
            is_changing: false,
            is_updating: false,
            is_installing_warp: false,
            is_enabling_warp: false,
            input_focused: false,
            focus_handle,
        }
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.auto_rotate && !self.is_changing && !self.is_updating {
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

    fn set_interval_seconds(&mut self, secs: u64, save: bool, cx: &mut Context<Self>) {
        let secs = secs.clamp(5, 86400);
        self.interval_secs = secs;
        self.interval_input = secs.to_string();
        self.seconds_left = secs;
        if save {
            let mut cfg = core::load_config();
            cfg.interval_secs = secs;
            let _ = core::save_config(&cfg);
        }
        cx.notify();
    }

    fn trigger_rotation(&mut self, cx: &mut Context<Self>, from_auto: bool) {
        if self.is_changing || self.is_updating || self.is_installing_warp || self.is_enabling_warp {
            return;
        }
        self.is_changing = true;
        self.status = if from_auto {
            "Rotating WARP IP...".to_string()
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
        let proxy = core::load_config().proxy;

        cx.spawn(async move |this, cx: &mut gpui::AsyncApp| {
            let result = cx
                .background_spawn(async move { core::rotate_ip(&proxy, previous_opt.as_deref()) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(new_ip) => {
                        let changed = new_ip != this.current_ip;
                        this.current_ip = new_ip.clone();
                        this.status = if changed {
                            "IP changed".to_string()
                        } else {
                            "IP unchanged (kept current)".to_string()
                        };
                        let mut st = core::load_state();
                        st.current_ip = Some(new_ip);
                        st.last_status = Some(this.status.clone());
                        st.updated_at_unix = Some(core::now_unix());
                        let _ = core::save_state(&st);
                    }
                    Err(e) => {
                        this.status = format!("Error: {e}");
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
            self.status = "Auto rotate on".to_string();
            self.trigger_rotation(cx, true);
        } else {
            self.status = "Auto rotate off".to_string();
        }
        cx.notify();
    }

    fn refresh_ip(&mut self, cx: &mut Context<Self>) {
        if self.is_changing || self.is_updating || self.is_installing_warp || self.is_enabling_warp {
            return;
        }
        let status_prev = self.status.clone();
        self.status = "Checking IP...".to_string();
        let proxy = core::load_config().proxy;
        cx.spawn(async move |this, cx: &mut gpui::AsyncApp| {
            let proxy_clone = proxy.clone();
            let ip = cx
                .background_spawn(async move { core::fetch_ip(&proxy_clone).ok() })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Some(ip) = ip {
                    this.current_ip = ip;
                    this.status = "IP verified".to_string();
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

    fn copy_ip(&mut self, cx: &mut Context<Self>) {
        let ip = self.current_ip.trim().to_string();
        if ip.is_empty() || ip == "Checking..." || ip == "Unavailable" {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(ip));
        self.status = "IP copied".to_string();
        cx.notify();
    }

    fn check_for_updates(&mut self, cx: &mut Context<Self>) {
        if self.is_updating || self.is_changing || self.is_installing_warp || self.is_enabling_warp {
            return;
        }
        self.is_updating = true;
        self.status = "Checking for update...".to_string();
        cx.notify();

        cx.spawn(async move |this, cx: &mut gpui::AsyncApp| {
            let result = cx.background_spawn(async move { core::perform_update() }).await;
            let _ = this.update(cx, |this, cx| {
                this.is_updating = false;
                match result {
                    Ok(msg) => {
                        this.status = msg;
                    }
                    Err(e) => {
                        this.status = format!("Update failed: {e}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn enable_warp_service(&mut self, cx: &mut Context<Self>) {
        if self.is_updating || self.is_changing || self.is_installing_warp || self.is_enabling_warp {
            return;
        }
        self.is_enabling_warp = true;
        self.status = "Enabling WARP service...".to_string();
        cx.notify();

        cx.spawn(async move |this, cx: &mut gpui::AsyncApp| {
            let result = cx.background_spawn(async move { core::enable_warp_service() }).await;
            let _ = this.update(cx, |this, cx| {
                this.is_enabling_warp = false;
                match result {
                    Ok(msg) => this.status = msg,
                    Err(e) => this.status = format!("Enable WARP failed: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn install_warp(&mut self, cx: &mut Context<Self>) {
        if self.is_updating || self.is_changing || self.is_installing_warp || self.is_enabling_warp {
            return;
        }
        self.is_installing_warp = true;
        self.status = "Installing Cloudflare WARP...".to_string();
        cx.notify();

        cx.spawn(async move |this, cx: &mut gpui::AsyncApp| {
            let result = cx.background_spawn(async move { core::install_warp() }).await;
            let _ = this.update(cx, |this, cx| {
                this.is_installing_warp = false;
                match result {
                    Ok(msg) => this.status = msg,
                    Err(e) => this.status = format!("Install WARP failed: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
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
                let secs = self.parsed_interval().clamp(5, 86400);
                self.set_interval_seconds(secs, true, cx);
                self.status = format!("Interval set to {}s", secs);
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

    fn format_countdown(secs: u64) -> String {
        let m = secs / 60;
        let s = secs % 60;
        format!("{m:02}:{s:02}")
    }
}

impl Focusable for WarpWidget {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn glass_panel() -> gpui::Div {
    div()
        .rounded(px(16.))
        .bg(panel_fill())
        .border_1()
        .border_color(stroke())
}

fn control_button_base(id: &'static str, label: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(42.))
        .flex_1()
        .rounded(px(12.))
        .border_1()
        .border_color(stroke())
        .bg(fill())
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(text_1())
        .hover(|s| s.bg(fill_hover()).cursor_pointer())
        .cursor(CursorStyle::PointingHand)
        .child(label)
}

fn window_control(
    symbol: &'static str,
    cx: &mut Context<WarpWidget>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let (id, icon) = match symbol {
        "minimize" => ("wc-min", "—"),
        "maximize" => ("wc-max", "□"),
        "close" => ("wc-close", "×"),
        _ => ("wc-other", "•"),
    };
    div()
        .id(id)
        .size(px(28.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.))
        .text_color(text_2())
        .hover(|s| s.bg(fill_hover()).text_color(text_1()).cursor_pointer())
        .cursor(CursorStyle::PointingHand)
        .on_mouse_up(MouseButton::Left, cx.listener(move |_, _, window, cx| on_click(window, cx)))
        .child(icon)
}
impl Render for WarpWidget {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ip = self.current_ip.clone();
        let status = self.status.clone();
        let auto_on = self.auto_rotate;
        let is_changing = self.is_changing;
        let is_updating = self.is_updating;
        let is_installing_warp = self.is_installing_warp;
        let is_enabling_warp = self.is_enabling_warp;
        let busy = is_changing || is_updating || is_installing_warp || is_enabling_warp;
        let seconds_left = self.seconds_left;
        let interval_secs = self.interval_secs.max(1);
        let interval_display = if self.interval_input.is_empty() {
            String::new()
        } else {
            self.interval_input.clone()
        };

        let ip_available = !(ip == "Checking..." || ip == "Unavailable" || ip.is_empty());
        let dot_on = ip_available && !is_changing;

        let countdown = if auto_on {
            Self::format_countdown(seconds_left)
        } else {
            "--:--".to_string()
        };

        let progress = if auto_on {
            let done = interval_secs.saturating_sub(seconds_left);
            ((done as f32 / interval_secs as f32) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };

        let status_is_error = status.to_lowercase().contains("error")
            || status.to_lowercase().contains("failed")
            || status.to_lowercase().contains("unavailable");
        let status_color = if status_is_error { rgba(0xffffffb3) } else { text_2() };

        let version = format!("v{}", core::current_version());
        let update_label = if is_updating { "Updating..." } else { "Check for update" };

        div()
            .id("root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                if this.input_focused {
                    this.on_input_key_down(event, cx);
                }
            }))
            .size_full()
            .bg(rgba(0x00000000))
            .p(px(0.))
            .child(
                div()
                    .id("win")
                    .size_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .rounded(px(22.))
                    .bg(window_fill())
                    .border_1()
                    .border_color(stroke())
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left(px(22.))
                            .right(px(22.))
                            .h(px(1.))
                            .bg(stroke_hi()),
                    )
                    // top highlight + shadow feel (GPUI has no inset shadow; use borders/layers)
                    .child(
                        // Title bar (left side draggable, controls clickable)
                        div()
                            .id("titlebar")
                            .h(px(48.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pl(px(18.))
                            .pr(px(12.))
                            .border_b_1()
                            .border_color(stroke())
                            .child(
                                div()
                                    .id("titlebar-drag")
                                    .flex()
                                    .flex_1()
                                    .items_center()
                                    .gap(px(8.))
                                    .h_full()
                                    .cursor(CursorStyle::OpenHand)
                                    .on_mouse_down(MouseButton::Left, cx.listener(|_, _, window, _cx| {
                                        window.start_window_move();
                                    }))
                                    .child(
                                        div()
                                            .size(px(6.))
                                            .rounded_full()
                                            .bg(if dot_on { text_1() } else { text_3() }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(text_2())
                                            .child("WARP IPv6"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .child(window_control("minimize", cx, |window, _| window.minimize_window()))
                                    .child(window_control("maximize", cx, |window, _| window.zoom_window()))
                                    .child(window_control("close", cx, |window, _| window.remove_window())),
                            ),
                    )
                    .child(
                        // Main content
                        div()
                            .id("main")
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_y_scroll()
                            .p(px(20.))
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .child(
                                // IP panel
                                glass_panel()
                                    .p(px(16.))
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(text_3())
                                            .child("CURRENT IPV6"),
                                    )
                                    .child(
                                        div()
                                            .mt(px(8.))
                                            .flex()
                                            .items_start()
                                            .justify_between()
                                            .gap(px(10.))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.))
                                                    .min_h(px(46.))
                                                    .text_size(px(15.))
                                                    .font_family("monospace")
                                                    .text_color(if is_changing { text_3() } else { text_1() })
                                                    .when(is_changing, |s| s.opacity(0.35))
                                                    .whitespace_normal()
                                                    .child(ip.clone()),
                                            )
                                            .child({
                                                let can_copy = !ip.is_empty() && ip != "Checking..." && ip != "Unavailable";
                                                let mut btn = div()
                                                    .id("btn-copy-ip")
                                                    .h(px(30.))
                                                    .px(px(12.))
                                                    .rounded_full()
                                                    .border_1()
                                                    .border_color(stroke())
                                                    .bg(fill())
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .text_size(px(12.))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(text_1())
                                                    .child("Copy");
                                                if can_copy {
                                                    btn = btn.hover(|s| s.bg(fill_hover()).cursor_pointer())
                                                        .cursor(CursorStyle::PointingHand)
                                                        .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _w, cx| {
                                                            this.copy_ip(cx);
                                                        }));
                                                } else {
                                                    btn = btn.opacity(0.4).cursor(CursorStyle::Arrow);
                                                }
                                                btn
                                            }),
                                    ),
                            )
                            .child(
                                // Actions row
                                div()
                                    .flex()
                                    .gap(px(8.))
                                    .child({
                                        let mut btn = control_button_base("btn-refresh", "Refresh IP");
                                        if busy {
                                            btn = btn.opacity(0.4).cursor(CursorStyle::Arrow);
                                        } else {
                                            btn = btn.on_mouse_up(MouseButton::Left, cx.listener(|this, _, _w, cx| {
                                                this.refresh_ip(cx);
                                            }));
                                        }
                                        btn
                                    })
                                    .child({
                                        let mut btn = control_button_base("btn-change", "Change IP")
                                            .bg(text_1())
                                            .text_color(rgba(0x000000ff))
                                            .border_color(rgba(0x00000000))
                                            .hover(|s| s.bg(rgba(0xffffffe0)).cursor_pointer());
                                        if busy {
                                            btn = btn.opacity(0.4).cursor(CursorStyle::Arrow);
                                        } else {
                                            btn = btn.on_mouse_up(MouseButton::Left, cx.listener(|this, _, _w, cx| {
                                                this.trigger_rotation(cx, false);
                                            }));
                                        }
                                        btn
                                    }),
                            )
                            .child(
                                // Auto rotate / interval panel
                                glass_panel()
                                    .p(px(16.))
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(12.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(2.))
                                                    .child(div().text_size(px(13.)).text_color(text_1()).child("Auto Rotate"))
                                                    .child(div().text_size(px(11.)).text_color(text_3()).child("Change IP on a timer")),
                                            )
                                            .child(
                                                // switch
                                                div()
                                                    .id("auto-switch")
                                                    .w(px(44.))
                                                    .h(px(26.))
                                                    .rounded_full()
                                                    .border_1()
                                                    .border_color(stroke())
                                                    .bg(if auto_on { fill_active() } else { fill() })
                                                    .flex()
                                                    .items_center()
                                                    .cursor(CursorStyle::PointingHand)
                                                    .hover(|s| s.bg(fill_hover()))
                                                    .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _w, cx| {
                                                        this.toggle_auto_rotate(cx);
                                                    }))
                                                    .child(
                                                        div()
                                                            .size(px(20.))
                                                            .rounded_full()
                                                            .bg(if auto_on { text_1() } else { text_2() })
                                                            .ml(if auto_on { px(20.) } else { px(2.) })
                                                            .mt(px(2.))
                                                            .mb(px(2.)),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .mt(px(14.))
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(12.))
                                            .flex_wrap()
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(2.))
                                                    .child(div().text_size(px(13.)).text_color(text_1()).child("Interval"))
                                                    .child(div().text_size(px(11.)).text_color(text_3()).child("Seconds between changes")),
                                            )
                                            .child(
                                                // interval stepper
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .overflow_hidden()
                                                    .rounded(px(12.))
                                                    .border_1()
                                                    .border_color(stroke())
                                                    .bg(fill())
                                                    .child(
                                                        div()
                                                            .id("dec-interval")
                                                            .w(px(30.))
                                                            .h(px(34.))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .text_size(px(15.))
                                                            .text_color(text_2())
                                                            .hover(|s| s.bg(fill_hover()).text_color(text_1()).cursor_pointer())
                                                            .cursor(CursorStyle::PointingHand)
                                                            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _w, cx| {
                                                                let v = this.parsed_interval().saturating_sub(5).max(5);
                                                                this.set_interval_seconds(v, false, cx);
                                                            }))
                                                            .child("−"),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("interval-input")
                                                            .w(px(56.))
                                                            .h(px(34.))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .border_l_1()
                                                            .border_r_1()
                                                            .border_color(stroke())
                                                            .cursor(CursorStyle::IBeam)
                                                            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                                                this.input_focused = true;
                                                                this.focus_handle.focus(window);
                                                                cx.notify();
                                                            }))
                                                            .child(
                                                                div()
                                                                    .text_size(px(13.))
                                                                    .font_family("monospace")
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(if self.input_focused || !self.interval_input.is_empty() { text_1() } else { text_3() })
                                                                    .child(if interval_display.is_empty() { "60".to_string() } else { interval_display }),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .px(px(8.))
                                                            .text_size(px(11.))
                                                            .text_color(text_3())
                                                            .child("s"),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("inc-interval")
                                                            .w(px(30.))
                                                            .h(px(34.))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .text_size(px(15.))
                                                            .text_color(text_2())
                                                            .hover(|s| s.bg(fill_hover()).text_color(text_1()).cursor_pointer())
                                                            .cursor(CursorStyle::PointingHand)
                                                            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _w, cx| {
                                                                let v = (this.parsed_interval() + 5).min(86400);
                                                                this.set_interval_seconds(v, false, cx);
                                                            }))
                                                            .child("+"),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        // progress bar
                                        div()
                                            .mt(px(14.))
                                            .h(px(3.))
                                            .w_full()
                                            .rounded(px(3.))
                                            .bg(fill_hover())
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .h_full()
                                                    .rounded(px(3.))
                                                    .bg(text_1())
                                                    .w(relative(progress / 100.0)),
                                            ),
                                    )
                                    .child(
                                        // status / countdown
                                        div()
                                            .mt(px(10.))
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(12.))
                                            .child(
                                                div()
                                                    .text_size(px(12.))
                                                    .text_color(status_color)
                                                    .child(status),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .font_family("monospace")
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(text_1())
                                                    .child(countdown),
                                            ),
                                    ),
                            )
                            .child(
                                // WARP setup actions (outside auto-rotate box)
                                div()
                                    .flex()
                                    .gap(px(8.))
                                    .child({
                                        let mut btn = control_button_base("btn-enable-warp", if is_enabling_warp { "Enabling..." } else { "Enable WARP" });
                                        if busy {
                                            btn = btn.opacity(0.4).cursor(CursorStyle::Arrow);
                                        } else {
                                            btn = btn.on_mouse_up(MouseButton::Left, cx.listener(|this, _, _w, cx| {
                                                this.enable_warp_service(cx);
                                            }));
                                        }
                                        btn
                                    })
                                    .child({
                                        let mut btn = control_button_base("btn-install-warp", if is_installing_warp { "Installing..." } else { "Install WARP" });
                                        if busy {
                                            btn = btn.opacity(0.4).cursor(CursorStyle::Arrow);
                                        } else {
                                            btn = btn.on_mouse_up(MouseButton::Left, cx.listener(|this, _, _w, cx| {
                                                this.install_warp(cx);
                                            }));
                                        }
                                        btn
                                    }),
                            ),
                    )
                    .child(
                        // Footer
                        div()
                            .h(px(48.))
                            .flex_shrink_0()
                            .px(px(20.))
                            .border_t_1()
                            .border_color(stroke())
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_family("monospace")
                                    .text_color(text_3())
                                    .child(version),
                            )
                            .child({
                                let mut btn = div()
                                    .id("btn-update")
                                    .h(px(30.))
                                    .px(px(14.))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(stroke())
                                    .bg(fill())
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(text_1())
                                    .hover(|s| s.bg(fill_hover()).cursor_pointer())
                                    .cursor(CursorStyle::PointingHand)
                                    .child(update_label);
                                if is_updating {
                                    btn = btn.opacity(0.5).cursor(CursorStyle::Arrow);
                                } else {
                                    btn = btn.on_mouse_up(MouseButton::Left, cx.listener(|this, _, _w, cx| {
                                        this.check_for_updates(cx);
                                    }));
                                }
                                btn
                            }),
                    ),
            )
    }
}

pub fn run() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(380.), px(500.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                window_min_size: Some(size(px(320.), px(420.))),
                is_resizable: true,
                window_background: WindowBackgroundAppearance::Blurred,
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
