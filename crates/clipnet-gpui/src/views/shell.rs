use crate::{
    app::{Desktop, MainView},
    icons,
    jobs::Job,
    theme::{os_label, status_label, Palette},
    ui,
};
use clipnet_core::config::SyncDirection;
use gpui::{div, linear_color_stop, linear_gradient, prelude::*, px, rgb, AnyElement, Context};

pub fn render_telemetry_bar(view: &MainView, p: Palette, cx: &mut Context<MainView>) -> AnyElement {
    let d = view.desktop.read(cx);
    let snap = &d.snapshot;
    let disabled = d.busy || d.demo;
    let status_color = p.status_color(snap.overall_status);
    let status_bg = p.status_bg(snap.overall_status);
    let status_text = if d.demo {
        "Demo Mode"
    } else {
        status_label(snap.overall_status)
    };
    let pair_count = d.pairs.len();
    let cb = &snap.clipboard_health;
    let health_dot = match cb.status {
        clipnet_core::clipboard::HealthLevel::Healthy => p.success,
        clipnet_core::clipboard::HealthLevel::Degraded => p.warning,
        clipnet_core::clipboard::HealthLevel::Error => p.danger,
    };
    let sync_dir = snap.sync_direction;
    let peer_label = if snap.connected_peers_count == 1 {
        "1 peer".to_owned()
    } else {
        format!("{} peers", snap.connected_peers_count)
    };
    let short_fp: String = snap.fingerprint.chars().take(9).collect();

    let desktop_pairs = view.desktop.clone();
    let desktop_health = view.desktop.clone();

    let directions = [
        (SyncDirection::Bidirectional, "Both", "arrow-left-right"),
        (SyncDirection::SendOnly, "Send", "arrow-up-right"),
        (SyncDirection::ReceiveOnly, "Recv", "arrow-down-left"),
        (SyncDirection::Paused, "Pause", "pause"),
    ];

    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .px_4()
        .py_2p5()
        .bg(p.header_bg)
        .border_b_1()
        .border_color(p.border)
        .flex_shrink_0()
        .child(
            // Left: Overall status pill + Peer count & RTT pill
            div()
                .flex()
                .items_center()
                .gap_2p5()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .py_1()
                        .rounded_full()
                        .bg(status_bg)
                        .border_1()
                        .border_color(status_color.opacity(0.35))
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(status_color)
                        .child(div().size_2p5().rounded_full().bg(status_color))
                        .child(status_text),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_2p5()
                        .py_1()
                        .rounded_full()
                        .bg(p.raised)
                        .border_1()
                        .border_color(p.border)
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(p.text)
                        .child(icons::icon("wifi", 13.0, p.accent))
                        .child(peer_label)
                        .when_some(snap.avg_rtt_ms, |this, rtt| {
                            this.child(
                                div()
                                    .pl_1p5()
                                    .ml_0p5()
                                    .border_l_1()
                                    .border_color(p.border_strong)
                                    .text_xs()
                                    .text_color(p.muted)
                                    .child(format!("{rtt} ms")),
                            )
                        }),
                ),
        )
        .child(
            // Right: Pair Requests + E2EE + Clipboard Engine Health + 4-Way Direction Switcher
            div()
                .flex()
                .items_center()
                .gap_2()
                .flex_shrink_0()
                .child(
                    div()
                        .id("top-pair-requests-btn")
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_2p5()
                        .py_1()
                        .rounded_full()
                        .border_1()
                        .border_color(if pair_count > 0 {
                            p.accent.opacity(0.55)
                        } else {
                            p.border
                        })
                        .bg(if pair_count > 0 { p.selected } else { p.raised })
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(if pair_count > 0 { p.accent } else { p.muted })
                        .cursor_pointer()
                        .hover(|s| s.bg(p.hover))
                        .on_click(move |_, _, cx| {
                            desktop_pairs.update(cx, |d, _| {
                                d.pairs_menu_open = !d.pairs_menu_open;
                                if d.pairs_menu_open {
                                    d.health_popover_open = false;
                                }
                            });
                            Desktop::notify_window(&desktop_pairs, cx);
                        })
                        .child(icons::icon(
                            "key-round",
                            13.0,
                            if pair_count > 0 { p.accent } else { p.subtle },
                        ))
                        .child("Pair Requests")
                        .when(pair_count > 0, |this| {
                            this.child(
                                div()
                                    .px_1p5()
                                    .rounded_full()
                                    .bg(p.accent_bg)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.accent_fg)
                                    .child(pair_count.to_string()),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_2p5()
                        .py_1()
                        .rounded_full()
                        .bg(p.raised)
                        .border_1()
                        .border_color(p.border)
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(p.muted)
                        .child(icons::icon("lock", 12.0, p.success))
                        .child("E2EE")
                        .child(div().text_color(p.subtle).child(short_fp)),
                )
                .child(
                    div()
                        .id("top-health-btn")
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_2p5()
                        .py_1()
                        .rounded_full()
                        .bg(p.raised)
                        .border_1()
                        .border_color(p.border)
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(p.text)
                        .cursor_pointer()
                        .hover(|s| s.border_color(p.accent.opacity(0.5)).bg(p.hover))
                        .on_click(move |_, _, cx| {
                            desktop_health.update(cx, |d, _| {
                                d.health_popover_open = !d.health_popover_open;
                                if d.health_popover_open {
                                    d.pairs_menu_open = false;
                                }
                            });
                            Desktop::notify_window(&desktop_health, cx);
                        })
                        .child(div().size_2().rounded_full().bg(health_dot))
                        .child(icons::icon(
                            if matches!(cb.status, clipnet_core::clipboard::HealthLevel::Healthy) {
                                "monitor-check"
                            } else {
                                "shield-alert"
                            },
                            13.0,
                            if matches!(cb.status, clipnet_core::clipboard::HealthLevel::Healthy) {
                                p.muted
                            } else {
                                p.warning
                            },
                        ))
                        .child(cb.backend_name.clone()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .p_0p5()
                        .rounded_lg()
                        .bg(p.input_bg)
                        .border_1()
                        .border_color(p.border)
                        .children(directions.into_iter().map(|(dir, label, icon_name)| {
                            let active = sync_dir == dir;
                            let is_pause = dir == SyncDirection::Paused;
                            let desktop = view.desktop.clone();
                            let active_bg = if is_pause { p.warning } else { p.accent_bg };
                            let fg = if active { p.accent_fg } else { p.muted };
                            let mut btn = div()
                                .id(gpui::SharedString::from(format!("top-dir-{label}")))
                                .flex()
                                .items_center()
                                .gap_1()
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .text_xs()
                                .font_weight(if active {
                                    gpui::FontWeight::BOLD
                                } else {
                                    gpui::FontWeight::MEDIUM
                                })
                                .text_color(fg)
                                .when(active, |this| this.bg(active_bg))
                                .child(icons::icon(icon_name, 13.0, fg))
                                .child(label);
                            if disabled {
                                btn = btn.opacity(0.5);
                            } else {
                                btn = btn
                                    .cursor_pointer()
                                    .when(!active, |this| this.hover(|s| s.text_color(p.text)))
                                    .on_click(move |_, _, cx| {
                                        Desktop::execute(&desktop, Job::Direction(dir), false, cx);
                                    });
                            }
                            btn
                        })),
                ),
        )
        .into_any_element()
}

pub fn render_sidebar(view: &MainView, p: Palette, cx: &mut Context<MainView>) -> AnyElement {
    let d = view.desktop.read(cx);
    let tab = d.tab;
    let snap = &d.snapshot;
    let disabled = d.busy || d.demo;
    let pair_count = d.pairs.len();

    let active_profiles = snap
        .profile_statuses
        .iter()
        .filter(|ps| ps.state != "disabled")
        .count();
    let has_diag_warning = !matches!(
        snap.clipboard_health.status,
        clipnet_core::clipboard::HealthLevel::Healthy
    ) || snap.embedded_hub.error.is_some()
        || snap.profile_statuses.iter().any(|ps| ps.state == "error");

    let clip_badge: Option<(String, bool)> = if snap.active_transfers_count > 0 {
        Some((format!("{} xfer", snap.active_transfers_count), true))
    } else {
        None
    };
    let dev_badge: Option<(String, bool)> = if pair_count > 0 {
        Some((format!("{pair_count} pair!"), true))
    } else if snap.connected_peers_count > 0 {
        Some((snap.connected_peers_count.to_string(), false))
    } else if !snap.discovered_peers.is_empty() {
        Some((format!("{} near", snap.discovered_peers.len()), false))
    } else {
        None
    };
    let conn_badge: Option<(String, bool)> = if snap.embedded_hub.running {
        Some(("Hub ON".into(), false))
    } else if active_profiles > 0 {
        Some((active_profiles.to_string(), false))
    } else {
        None
    };

    let nav_items: [(usize, &str, &'static str, Option<(String, bool)>, bool); 4] = [
        (0, "Clipboard", "clipboard-list", clip_badge, false),
        (1, "Devices", "laptop", dev_badge, false),
        (2, "Connections", "network", conn_badge, false),
        (3, "Settings", "settings", None, has_diag_warning),
    ];

    let d_pending = view.desktop.clone();
    let d_send = view.desktop.clone();
    let d_qr = view.desktop.clone();

    div()
        .w(px(224.))
        .flex_shrink_0()
        .h_full()
        .flex()
        .flex_col()
        .justify_between()
        .bg(p.sidebar)
        .border_r_1()
        .border_color(p.border)
        .p_3()
        .child(
            // Top: Brand + Nav + Pending Pair Alert
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .px_2()
                        .pt_1()
                        .pb_4()
                        .child(
                            div()
                                .size_9()
                                .flex_shrink_0()
                                .rounded_xl()
                                .bg(linear_gradient(
                                    135.0,
                                    linear_color_stop(rgb(0x22d3ee), 0.0),
                                    linear_color_stop(rgb(0x0284c7), 1.0),
                                ))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icons::icon("network", 19.0, p.accent_fg)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(p.text)
                                                .child("ClipboardNet"),
                                        )
                                        .child(
                                            div()
                                                .px_1p5()
                                                .py_0p5()
                                                .rounded_sm()
                                                .bg(p.raised)
                                                .text_xs()
                                                .text_color(p.muted)
                                                .child(format!("v{}", crate::profile::APP_VERSION)),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.subtle)
                                        .child("Cross-OS Sync · GPUI"),
                                ),
                        ),
                )
                .children(nav_items.into_iter().map(
                    |(index, label, icon_name, badge, warning_dot)| {
                        let active = tab == index;
                        let desktop = view.desktop.clone();
                        div()
                            .id(("nav", index))
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_3()
                            .py_2p5()
                            .rounded_xl()
                            .cursor_pointer()
                            .bg(if active {
                                p.selected
                            } else {
                                p.sidebar.opacity(0.0)
                            })
                            .hover(|s| s.bg(if active { p.selected } else { p.hover }))
                            .text_sm()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(if active { p.accent } else { p.muted })
                            .on_click(move |_, _, cx| {
                                desktop.update(cx, |d, _| {
                                    d.tab = index;
                                    d.pairs_menu_open = false;
                                    d.health_popover_open = false;
                                });
                                if index == 2 {
                                    Desktop::refresh_ips(&desktop, cx);
                                }
                                Desktop::notify_window(&desktop, cx);
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2p5()
                                    .child(icons::icon(
                                        icon_name,
                                        16.0,
                                        if active { p.accent } else { p.muted },
                                    ))
                                    .child(label),
                            )
                            .when_some(badge, |this, (text, pulse)| {
                                this.child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded_full()
                                        .bg(if pulse { p.accent_bg } else { p.raised })
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(if pulse { p.accent_fg } else { p.muted })
                                        .child(text),
                                )
                            })
                            .when(warning_dot, |this| {
                                this.child(div().size_2().rounded_full().bg(p.warning))
                            })
                    },
                ))
                .when(pair_count > 0, |this| {
                    this.child(
                        div()
                            .id("sidebar-pending-pairs")
                            .mt_2()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .bg(p.selected)
                            .border_1()
                            .border_color(p.accent.opacity(0.45))
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(p.accent)
                            .cursor_pointer()
                            .hover(|s| s.bg(p.accent_bg.opacity(0.22)))
                            .on_click(move |_, _, cx| {
                                d_pending.update(cx, |d, _| {
                                    d.pairs_menu_open = true;
                                    d.health_popover_open = false;
                                });
                                Desktop::notify_window(&d_pending, cx);
                            })
                            .child(icons::icon("key-round", 15.0, p.accent))
                            .child(div().min_w_0().truncate().child(format!(
                                "{pair_count} Pending Pair Request{}",
                                if pair_count > 1 { "s" } else { "" }
                            ))),
                    )
                }),
        )
        .child(
            // Bottom: Quick Actions + This Machine Card
            div()
                .flex()
                .flex_col()
                .gap_2p5()
                .child(
                    div()
                        .flex()
                        .gap_1p5()
                        .child(div().flex_1().child(ui::button_with_icon(
                            "sidebar-send-files",
                            "send",
                            "Send File",
                            ui::ButtonTone::Primary,
                            disabled,
                            p,
                            move |_, cx| {
                                Desktop::execute(&d_send, Job::PickFiles, false, cx);
                            },
                        )))
                        .child(div().flex_1().child(ui::button_with_icon(
                            "sidebar-qr-uri",
                            "qr-code",
                            "QR / URI",
                            ui::ButtonTone::Secondary,
                            disabled,
                            p,
                            move |_, cx| {
                                Desktop::execute(&d_qr, Job::OpenQrModal, false, cx);
                            },
                        ))),
                )
                .child(
                    div()
                        .p_2p5()
                        .rounded_xl()
                        .bg(p.panel)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(snap.device_name.clone()),
                                )
                                .child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(p.raised)
                                        .text_xs()
                                        .text_color(p.muted)
                                        .child(os_label(&snap.os).to_owned()),
                                ),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_xs()
                                .text_color(p.subtle)
                                .child(format!("FP: {}", snap.fingerprint)),
                        ),
                ),
        )
        .into_any_element()
}
