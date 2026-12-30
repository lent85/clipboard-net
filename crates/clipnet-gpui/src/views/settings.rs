use crate::{
    app::{Desktop, MainView},
    forms::{self, FormKind},
    icons,
    jobs::Job,
    theme::{format_time_hms, Palette},
    ui::{self, ButtonTone},
};
use clipnet_core::config::ThemeMode;
use gpui::{div, prelude::*, px, rgb, AnyElement, Context};

pub fn render_settings_view(view: &MainView, p: Palette, cx: &mut Context<MainView>) -> AnyElement {
    let d = view.desktop.read(cx);
    let disabled = d.busy || d.demo;
    let cfg = d.config.clone();
    let snap = &d.snapshot;
    let copied_diag = d.copied_key.as_deref() == Some("diag");

    let d_name = view.desktop.clone();
    let d_tray = view.desktop.clone();
    let d_min = view.desktop.clone();
    let d_notif = view.desktop.clone();
    let d_auto = view.desktop.clone();
    let d_rel = view.desktop.clone();
    let d_limits = view.desktop.clone();
    let d_fmt_text = view.desktop.clone();
    let d_fmt_html = view.desktop.clone();
    let d_fmt_img = view.desktop.clone();
    let d_fmt_files = view.desktop.clone();
    let d_pw = view.desktop.clone();
    let d_filters = view.desktop.clone();
    let d_reset = view.desktop.clone();
    let d_diag = view.desktop.clone();

    let general_card = ui::card(p)
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(icons::icon("sliders", 16.0, p.accent))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(p.text)
                                .child("General & System Behavior"),
                        ),
                )
                .child(ui::button_with_icon(
                    "edit-device-name-btn",
                    "pencil",
                    "Edit Device Name",
                    ButtonTone::Secondary,
                    disabled,
                    p,
                    move |_, cx| {
                        let pal = Desktop::current_palette(&d_name, cx);
                        let cfg = d_name.read(cx).config.clone();
                        let form = forms::settings(&cfg, 3, pal, cx);
                        d_name.update(cx, |d, _| d.form = Some(form));
                        Desktop::notify_window(&d_name, cx);
                    },
                )),
        )
        .child(
            div()
                .flex()
                .gap_4()
                .child(
                    div()
                        .flex_1()
                        .p_2p5()
                        .rounded_xl()
                        .bg(p.input_bg)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(div().text_xs().text_color(p.subtle).child("Device Name"))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(cfg.identity.device_name.clone()),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .p_2p5()
                        .rounded_xl()
                        .bg(p.input_bg)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().text_color(p.subtle).child("Theme"))
                        .child(
                            div().flex().gap_1p5().children(
                                [
                                    (ThemeMode::Dark, "Dark"),
                                    (ThemeMode::Light, "Light"),
                                    (ThemeMode::System, "System"),
                                ]
                                .into_iter()
                                .map(|(mode, label)| {
                                    let active = cfg.ui.theme == mode;
                                    let d_theme = view.desktop.clone();
                                    let mut next_cfg = cfg.clone();
                                    next_cfg.ui.theme = mode;
                                    div()
                                        .id(gpui::SharedString::from(format!("theme-{label}")))
                                        .px_2p5()
                                        .py_1()
                                        .rounded_md()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .bg(if active { p.accent_bg } else { p.raised })
                                        .text_color(if active { p.accent_fg } else { p.muted })
                                        .when(!disabled, |el| {
                                            el.cursor_pointer().on_click(move |_, _, cx| {
                                                Desktop::execute(
                                                    &d_theme,
                                                    Job::QuickUpdateConfig(Box::new(
                                                        next_cfg.clone(),
                                                    )),
                                                    false,
                                                    cx,
                                                );
                                            })
                                        })
                                        .child(label)
                                }),
                            ),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .gap_4()
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child({
                            let mut next = cfg.clone();
                            next.ui.minimize_to_tray = !cfg.ui.minimize_to_tray;
                            ui::checkbox(
                                "set-tray",
                                "Minimize to System Tray on close",
                                cfg.ui.minimize_to_tray,
                                disabled,
                                p,
                                move |_, cx| {
                                    Desktop::execute(
                                        &d_tray,
                                        Job::QuickUpdateConfig(Box::new(next.clone())),
                                        false,
                                        cx,
                                    );
                                },
                            )
                        })
                        .child({
                            let mut next = cfg.clone();
                            next.ui.notifications_enabled = !cfg.ui.notifications_enabled;
                            ui::checkbox(
                                "set-notif",
                                "Show desktop notifications for incoming syncs",
                                cfg.ui.notifications_enabled,
                                disabled,
                                p,
                                move |_, cx| {
                                    Desktop::execute(
                                        &d_notif,
                                        Job::QuickUpdateConfig(Box::new(next.clone())),
                                        false,
                                        cx,
                                    );
                                },
                            )
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child({
                            let mut next = cfg.clone();
                            next.ui.start_minimized = !cfg.ui.start_minimized;
                            ui::checkbox(
                                "set-min",
                                "Start minimized in Tray",
                                cfg.ui.start_minimized,
                                disabled,
                                p,
                                move |_, cx| {
                                    Desktop::execute(
                                        &d_min,
                                        Job::QuickUpdateConfig(Box::new(next.clone())),
                                        false,
                                        cx,
                                    );
                                },
                            )
                        })
                        .child({
                            let mut next = cfg.clone();
                            next.ui.autostart = !cfg.ui.autostart;
                            ui::checkbox(
                                "set-auto",
                                "Launch automatically on OS login",
                                cfg.ui.autostart,
                                disabled,
                                p,
                                move |_, cx| {
                                    Desktop::execute(
                                        &d_auto,
                                        Job::QuickUpdateConfig(Box::new(next.clone())),
                                        false,
                                        cx,
                                    );
                                },
                            )
                        }),
                ),
        )
        .child({
            let mut next = cfg.clone();
            next.ui.release_webview_on_close = !cfg.ui.release_webview_on_close;
            ui::checkbox(
                "set-release-mem",
                "Release interface memory when closing to tray (sync stays active)",
                cfg.ui.release_webview_on_close,
                disabled || !cfg.ui.minimize_to_tray,
                p,
                move |_, cx| {
                    Desktop::execute(
                        &d_rel,
                        Job::QuickUpdateConfig(Box::new(next.clone())),
                        false,
                        cx,
                    );
                },
            )
        });

    let formats_card = ui::card(p)
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(p.text)
                        .child("Formats, File Limits & Storage"),
                )
                .child(ui::button_with_icon(
                    "edit-limits-btn",
                    "folder-open",
                    "Edit Limits & Folder",
                    ButtonTone::Secondary,
                    disabled,
                    p,
                    move |_, cx| {
                        let pal = Desktop::current_palette(&d_limits, cx);
                        let cfg = d_limits.read(cx).config.clone();
                        let form = forms::settings(&cfg, 1, pal, cx);
                        d_limits.update(cx, |d, _| d.form = Some(form));
                        Desktop::notify_window(&d_limits, cx);
                    },
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_4()
                .child({
                    let mut next = cfg.clone();
                    next.formats.text = !cfg.formats.text;
                    ui::checkbox(
                        "fmt-text",
                        "Plain Text",
                        cfg.formats.text,
                        disabled,
                        p,
                        move |_, cx| {
                            Desktop::execute(
                                &d_fmt_text,
                                Job::QuickUpdateConfig(Box::new(next.clone())),
                                false,
                                cx,
                            );
                        },
                    )
                })
                .child({
                    let mut next = cfg.clone();
                    next.formats.html = !cfg.formats.html;
                    ui::checkbox(
                        "fmt-html",
                        "Rich HTML",
                        cfg.formats.html,
                        disabled,
                        p,
                        move |_, cx| {
                            Desktop::execute(
                                &d_fmt_html,
                                Job::QuickUpdateConfig(Box::new(next.clone())),
                                false,
                                cx,
                            );
                        },
                    )
                })
                .child({
                    let mut next = cfg.clone();
                    next.formats.image = !cfg.formats.image;
                    ui::checkbox(
                        "fmt-img",
                        "Images (PNG)",
                        cfg.formats.image,
                        disabled,
                        p,
                        move |_, cx| {
                            Desktop::execute(
                                &d_fmt_img,
                                Job::QuickUpdateConfig(Box::new(next.clone())),
                                false,
                                cx,
                            );
                        },
                    )
                })
                .child({
                    let mut next = cfg.clone();
                    next.formats.files = !cfg.formats.files;
                    ui::checkbox(
                        "fmt-files",
                        "Files & Folders",
                        cfg.formats.files,
                        disabled,
                        p,
                        move |_, cx| {
                            Desktop::execute(
                                &d_fmt_files,
                                Job::QuickUpdateConfig(Box::new(next.clone())),
                                false,
                                cx,
                            );
                        },
                    )
                }),
        )
        .child(
            div()
                .flex()
                .gap_3()
                .child(metric_box(
                    "Auto-Accept File Limit",
                    format!("{} MB", cfg.formats.max_auto_sync_mb),
                    p,
                ))
                .child(metric_box(
                    "Max Inline Image",
                    format!("{} MB", cfg.formats.max_inline_image_mb),
                    p,
                ))
                .child(metric_box(
                    "History Retention",
                    format!("{} items", cfg.ui.history_limit),
                    p,
                )),
        )
        .child(
            div()
                .p_2p5()
                .rounded_xl()
                .bg(p.input_bg)
                .border_1()
                .border_color(p.border)
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(p.subtle)
                        .child("Received Files Folder"),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .text_color(p.text)
                        .child(cfg.ui.download_dir.clone()),
                ),
        );

    let privacy_card = ui::card(p)
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(icons::icon("shield", 16.0, p.success))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(p.text)
                                .child("Privacy & Identity"),
                        ),
                )
                .child(ui::button_with_icon(
                    "reset-id-btn",
                    "refresh-cw",
                    "Regenerate Keypair",
                    ButtonTone::Secondary,
                    disabled,
                    p,
                    move |_, cx| {
                        d_reset.update(cx, |d, _| {
                            d.confirmation = Some(Job::Reset);
                            d.form = Some(forms::confirm(
                                FormKind::Confirm,
                                "Reset device identity?",
                                "Trusted devices will need to pair again.",
                                "Reset",
                            ));
                        });
                        Desktop::notify_window(&d_reset, cx);
                    },
                )),
        )
        .child({
            let mut next = cfg.clone();
            next.privacy.skip_password_managers = !cfg.privacy.skip_password_managers;
            ui::checkbox(
                "priv-pw",
                "Skip sensitive password-manager text secrets (KeePassXC / KDE / macOS Concealed / Windows ExcludeClipboardContent)",
                cfg.privacy.skip_password_managers,
                disabled,
                p,
                move |_, cx| {
                    Desktop::execute(
                        &d_pw,
                        Job::QuickUpdateConfig(Box::new(next.clone())),
                        false,
                        cx,
                    );
                },
            )
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(p.subtle)
                        .child(format!(
                            "Identity Fingerprint: {} · {} blocked regex pattern(s)",
                            snap.fingerprint,
                            cfg.privacy.blocked_patterns.len()
                        )),
                )
                .child(ui::button(
                    "edit-filters-btn",
                    "Edit Filters",
                    ButtonTone::Secondary,
                    disabled,
                    p,
                    move |_, cx| {
                        let pal = Desktop::current_palette(&d_filters, cx);
                        let cfg = d_filters.read(cx).config.clone();
                        let form = forms::settings(&cfg, 2, pal, cx);
                        d_filters.update(cx, |d, _| d.form = Some(form));
                        Desktop::notify_window(&d_filters, cx);
                    },
                )),
        );

    let diagnostics_card = ui::card(p)
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(icons::icon("terminal", 16.0, p.accent))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(p.text)
                                .child("Live Diagnostics & Event Log"),
                        ),
                )
                .child(ui::button_with_icon(
                    "copy-diag-btn",
                    if copied_diag { "check" } else { "copy" },
                    if copied_diag {
                        "Copied Report"
                    } else {
                        "Copy Diagnostics JSON"
                    },
                    ButtonTone::Secondary,
                    disabled,
                    p,
                    move |_, cx| {
                        Desktop::flash_copied(&d_diag, "diag", cx);
                        Desktop::execute(&d_diag, Job::Diagnostics, false, cx);
                    },
                )),
        )
        .child(
            div()
                .p_3()
                .rounded_xl()
                .bg(p.input_bg)
                .border_1()
                .border_color(p.border)
                .flex()
                .gap_3()
                .child(metric_plain(
                    "Clipboard Backend",
                    snap.clipboard_health.backend_name.clone(),
                    p,
                ))
                .child(metric_plain(
                    "Display Session",
                    snap.clipboard_health.session_type.clone(),
                    p,
                ))
                .child(metric_plain(
                    "Detail",
                    snap.clipboard_health.detail.clone(),
                    p,
                )),
        )
        .child(
            div()
                .id("diagnostics-log-scroll")
                .max_h(px(210.))
                .overflow_y_scroll()
                .p_3()
                .rounded_xl()
                .bg(rgb(0x020617))
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_1()
                .when(snap.recent_logs.is_empty(), |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x64748b))
                            .child("No logs recorded yet."),
                    )
                })
                .children(snap.recent_logs.iter().rev().take(40).map(|entry| {
                    let level_upper = entry.level.to_ascii_uppercase();
                    let level_color = match entry.level.as_str() {
                        "error" => rgb(0xfb7185),
                        "info" => rgb(0x22d3ee),
                        "warn" => rgb(0xfbbf24),
                        _ => rgb(0x94a3b8),
                    };
                    div()
                        .flex()
                        .gap_1p5()
                        .text_xs()
                        .child(
                            div()
                                .text_color(rgb(0x64748b))
                                .flex_shrink_0()
                                .child(format_time_hms(entry.timestamp_ms)),
                        )
                        .child(
                            div()
                                .text_color(level_color)
                                .flex_shrink_0()
                                .child(format!("[{level_upper}]")),
                        )
                        .child(
                            div()
                                .text_color(rgb(0xcbd5e1))
                                .min_w_0()
                                .child(entry.message.clone()),
                        )
                })),
        );

    div()
        .id("settings-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(&view.content_scroll)
        .child(
            div()
                .w_full()
                .max_w(px(1024.))
                .mx_auto()
                .flex()
                .flex_col()
                .gap_5()
                .child(general_card)
                .child(formats_card)
                .child(privacy_card)
                .child(diagnostics_card),
        )
        .into_any_element()
}

fn metric_box(label: &'static str, value: String, p: Palette) -> AnyElement {
    div()
        .flex_1()
        .p_2p5()
        .rounded_xl()
        .bg(p.input_bg)
        .border_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .gap_0p5()
        .child(div().text_xs().text_color(p.subtle).child(label))
        .child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(p.text)
                .child(value),
        )
        .into_any_element()
}

fn metric_plain(label: &'static str, value: String, p: Palette) -> AnyElement {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_0p5()
        .child(div().text_xs().text_color(p.subtle).child(label))
        .child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(p.text)
                .truncate()
                .child(value),
        )
        .into_any_element()
}
