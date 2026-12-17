use gpui::{
    div, img, prelude::*, px, rgb, rgba, size, App, Application, Bounds, Context, CursorStyle,
    FocusHandle, Focusable, FontWeight, Image, ImageFormat, KeyDownEvent, MouseButton, Render,
    Timer, Window, WindowBackgroundAppearance, WindowBounds, WindowOptions,
};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use crate::core;

const LOGO_PNG: &[u8] = include_bytes!("../assets/warp.png");

fn logo_image() -> Arc<Image> {
    static LOGO: OnceLock<Arc<Image>> = OnceLock::new();
    LOGO.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, LOGO_PNG.to_vec())))
        .clone()
}

struct WarpWidget {
    current_ip: String,
    status: String,
    auto_rotate: bool,
    interval_input: String,
    interval_secs: u64,
    seconds_left: u64,
    is_changing: bool,
    is_updating: bool,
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
            status: "Ready".to_string(),
            auto_rotate: false,
            interval_input: interval.to_string(),
            interval_secs: interval,
            seconds_left: interval,
            is_changing: false,
            is_updating: false,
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

    fn trigger_rotation(&mut self, cx: &mut Context<Self>, from_auto: bool) {
        if self.is_changing || self.is_updating {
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
                            "IP changed successfully".to_string()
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
            self.trigger_rotation(cx, true);
        } else {
            self.status = "Auto-rotate OFF".to_string();
        }
        cx.notify();
    }

    fn check_for_updates(&mut self, cx: &mut Context<Self>) {
        if self.is_updating || self.is_changing {
            return;
        }
        self.is_updating = true;
        self.status = "Checking for updates...".to_string();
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

    fn refresh_ip(&mut self, cx: &mut Context<Self>) {
        if self.is_changing || self.is_updating {
            return;
        }
        let status_prev = self.status.clone();
        self.status = "Refreshing IP...".to_string();
        let proxy = core::load_config().proxy;
        cx.spawn(async move |this, cx: &mut gpui::AsyncApp| {
            let proxy_clone = proxy.clone();
            let ip = cx
                .background_spawn(async move { core::fetch_ip(&proxy_clone).ok() })
                .await;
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
                let mut cfg = core::load_config();
                cfg.interval_secs = self.interval_secs;
                let _ = core::save_config(&cfg);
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
        core::format_seconds(secs)
    }
}

impl Focusable for WarpWidget {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn wifi_icon() -> impl IntoElement {
    div()
        .size(px(28.))
        .items_center()
        .justify_center()
        .text_color(rgba(0xffffffcc))
        .text_xl()
        .child("📶")
}

fn refresh_icon_button(cx: &mut Context<WarpWidget>) -> impl IntoElement {
    div()
        .id("refresh-ip")
        .text_xs()
        .px(px(10.))
        .py(px(5.))
        .rounded(px(10.))
        .bg(rgba(0xffffff14))
        .border_1()
        .border_color(rgba(0xffffff1f))
        .hover(|s| s.bg(rgba(0xffffff24)).cursor_pointer())
        .cursor(CursorStyle::PointingHand)
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _, _window, cx| {
                this.refresh_ip(cx);
            }),
        )
        .child("Refresh")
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

        let is_updating = self.is_updating;
        let auto_label = if auto_on { "Auto Rotate: ON" } else { "Auto Rotate: OFF" };
        let change_label = if is_changing { "Changing..." } else { "Change IP" };
        let update_label = if is_updating { "Updating..." } else { "Update" };

        let status_color = if status.contains("success")
            || status.contains("refreshed")
            || status.contains("Updated")
            || status.contains("up to date")
            || status == "Ready"
        {
            rgb(0xd7fff7)
        } else if status.contains("fail")
            || status.contains("unchanged")
            || status.contains("Unavailable")
            || status.contains("Error")
            || status.contains("Update failed")
        {
            rgb(0xffd2a8)
        } else {
            rgb(0xe8def8)
        };

        let timer_text = if auto_on {
            format!("Next change in {}", Self::format_seconds(seconds_left))
        } else {
            format!("Timer idle ({}s)", self.interval_secs)
        };

        let input_border = if self.input_focused { rgba(0xffffffaa) } else { rgba(0xffffff44) };
        let auto_border = if auto_on { rgba(0xa0ffde99) } else { rgba(0xffffff44) };
        let auto_bg = if auto_on { rgba(0x5bcdb055) } else { rgba(0xffffff24) };
        let dot_color = if auto_on { rgb(0x8de0d1) } else { rgb(0xd6c7e8) };

        // Transparent blurred glass UI (no in-app wallpaper) so desktop shows through.
        div()
            .id("root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                if this.input_focused {
                    this.on_input_key_down(event, cx);
                }
            }))
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(rgba(0x00000000))
            .child(
                // Main glass window
                div()
                    .absolute()
                    .inset(px(0.))
                    .rounded(px(28.))
                    .border_1()
                    .border_color(rgba(0xffffff66))
                    .bg(rgba(0x1a14284a))
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(
                        // Title bar (draggable area on left)
                        div()
                            .h(px(72.))
                            .px(px(22.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .border_b_1()
                            .border_color(rgba(0xffffff24))
                            .bg(rgba(0xffffff12))
                            .child(
                                div()
                                    .id("titlebar-drag-area")
                                    .flex()
                                    .flex_1()
                                    .items_center()
                                    .gap(px(12.))
                                    .h_full()
                                    .min_w(px(0.))
                                    .cursor(CursorStyle::OpenHand)
                                    .on_mouse_down(MouseButton::Left, cx.listener(|_, _, window, _cx| {
                                        window.start_window_move();
                                    }))
                                    .child(
                                        div()
                                            .size(px(40.))
                                            .flex_shrink_0()
                                            .rounded_full()
                                            .bg(rgba(0xffffff1a))
                                            .border_1()
                                            .border_color(rgba(0xffffff30))
                                            .items_center()
                                            .justify_center()
                                            .overflow_hidden()
                                            .child(
                                                img(logo_image())
                                                    .size(px(28.))
                                                    .rounded_full(),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(0xf7f2ff))
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child("WARP IP ROTATOR"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .pl(px(12.))
                                    .child(window_control(
                                        "minimize",
                                        rgba(0xffffff1f),
                                        rgba(0xffffff33),
                                        cx,
                                        |window, _cx| window.minimize_window(),
                                    ))
                                    .child(window_control(
                                        "maximize",
                                        rgba(0xffffff1f),
                                        rgba(0xffffff33),
                                        cx,
                                        |window, _cx| window.zoom_window(),
                                    ))
                                    .child(window_control(
                                        "close",
                                        rgba(0xff4b642f),
                                        rgba(0xff4b6460),
                                        cx,
                                        |window, _cx| window.remove_window(),
                                    )),
                            ),
                    )
                    .child(
                        // Content
                        div()
                            .id("content")
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_y_scroll()
                            .px(px(28.))
                            .py(px(24.))
                            .flex()
                            .flex_col()
                            .gap(px(22.))
                            .child(
                                // IP section
                                div()
                                    .flex()
                                    .items_start()
                                    .gap(px(16.))
                                    .flex_wrap()
                                    .child(
                                        div()
                                            .mt(px(4.))
                                            .size(px(34.))
                                            .flex_shrink_0()
                                            .items_center()
                                            .justify_center()
                                            .child(wifi_icon()),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .flex_1()
                                            .min_w(px(180.))
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(rgba(0xffffffb0))
                                                    .child("Current IPv6"),
                                            )
                                            .child(
                                                div()
                                                    .text_2xl()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(0xffffff))
                                                    .whitespace_normal()
                                                    .child(ip),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .child(refresh_icon_button(cx)),
                                    )
                                    .child(
                                        div()
                                            .id("update-btn")
                                            .text_xs()
                                            .px(px(10.))
                                            .py(px(5.))
                                            .rounded(px(10.))
                                            .bg(rgba(0xffffff14))
                                            .border_1()
                                            .border_color(rgba(0xffffff1f))
                                            .hover(|s| s.bg(rgba(0xffffff24)).cursor_pointer())
                                            .cursor(CursorStyle::PointingHand)
                                            .on_mouse_up(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _window, cx| {
                                                    this.check_for_updates(cx);
                                                }),
                                            )
                                            .child(update_label),
                                    ),
                            )
                            .child(
                                // Change IP button (pill glass)
                                div()
                                    .id("change-ip-btn")
                                    .h(px(74.))
                                    .w_full()
                                    .rounded(px(40.))
                                    .border_1()
                                    .border_color(rgba(0xffffff78))
                                    .bg(rgba(0x754a8f55))
                                    .hover(|s| s.bg(rgba(0x8a5aa766)).cursor_pointer())
                                    .cursor(CursorStyle::PointingHand)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(14.))
                                    .on_mouse_up(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _window, cx| {
                                            this.trigger_rotation(cx, false);
                                        }),
                                    )
                                    .child(
                                        div()
                                            .text_2xl()
                                            .text_color(rgb(0xffffff))
                                            .child("↻"),
                                    )
                                    .child(
                                        div()
                                            .text_xl()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(0xffffff))
                                            .child(change_label),
                                    ),
                            )
                            .child(
                                // Auto rotate row
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(14.))
                                    .flex_wrap()
                                    .child(
                                        div()
                                            .id("auto-rotate-btn")
                                            .h(px(56.))
                                            .min_w(px(240.))
                                            .px(px(22.))
                                            .rounded(px(30.))
                                            .border_1()
                                            .border_color(auto_border)
                                            .bg(auto_bg)
                                            .hover(|s| s.bg(if auto_on { rgba(0x69d8ba66) } else { rgba(0xffffff33) }).cursor_pointer())
                                            .cursor(CursorStyle::PointingHand)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .gap(px(10.))
                                            .on_mouse_up(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _window, cx| {
                                                    this.toggle_auto_rotate(cx);
                                                }),
                                            )
                                            .child(div().text_lg().child("⏱"))
                                            .child(
                                                div()
                                                    .text_base()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(0xf8f5ff))
                                                    .child(auto_label),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .flex_wrap()
                                            .child(div().text_sm().text_color(rgba(0xffffffb3)).child("every"))
                                            .child(
                                                div()
                                                    .id("interval-input")
                                                    .w(px(120.))
                                                    .h(px(56.))
                                                    .px(px(16.))
                                                    .rounded(px(22.))
                                                    .bg(rgba(0x17102b44))
                                                    .border_1()
                                                    .border_color(input_border)
                                                    .flex()
                                                    .items_center()
                                                    .cursor(CursorStyle::IBeam)
                                                    .on_mouse_up(
                                                        MouseButton::Left,
                                                        cx.listener(|this, _, window, cx| {
                                                            this.input_focused = true;
                                                            this.focus_handle.focus(window);
                                                            cx.notify();
                                                        }),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_lg()
                                                            .text_color(if self.interval_input.is_empty() {
                                                                rgba(0xffffff80)
                                                            } else {
                                                                rgb(0xffffff)
                                                            })
                                                            .child(interval_display),
                                                    ),
                                            )
                                            .child(div().text_sm().text_color(rgba(0xffffffb3)).child("sec")),
                                    ),
                            )
                            .child(
                                // Status area
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(10.))
                                    .pt(px(4.))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .child(div().text_sm().text_color(rgba(0xffffffaa)).child("⏳"))
                                            .child(div().text_sm().text_color(rgba(0xffffffcc)).child(timer_text)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .child(
                                                div()
                                                    .size(px(14.))
                                                    .rounded_full()
                                                    .bg(dot_color)
                                                    .border_1()
                                                    .border_color(rgba(0xffffff66)),
                                            )
                                            .child(div().text_sm().text_color(status_color).child(status)),
                                    ),
                            ),
                    ),
            )
    }
}

fn window_control(
    symbol: &'static str,
    bg: gpui::Rgba,
    hover: gpui::Rgba,
    cx: &mut Context<WarpWidget>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label = match symbol {
        "minimize" => "—",
        "maximize" => "□",
        "close" => "×",
        _ => "•",
    };
    let id = match symbol {
        "minimize" => "window-control-minimize",
        "maximize" => "window-control-maximize",
        "close" => "window-control-close",
        _ => "window-control-other",
    };
    div()
        .id(id)
        .size(px(34.))
        .rounded_full()
        .bg(bg)
        .border_1()
        .border_color(rgba(0xffffff2e))
        .flex()
        .items_center()
        .justify_center()
        .text_sm()
        .text_color(rgba(0xffffffe0))
        .hover(|s| s.bg(hover).cursor_pointer())
        .cursor(CursorStyle::PointingHand)
        .on_mouse_up(MouseButton::Left, cx.listener(move |_, _, window, cx| on_click(window, cx)))
        .child(label)
}

pub fn run() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(760.), px(460.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                window_min_size: Some(size(px(520.), px(360.))),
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
