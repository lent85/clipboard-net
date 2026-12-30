use crate::{
    app::{Desktop, MainView, ToastLevel},
    forms::{FieldWidget, FormKind},
    icons,
    jobs::Job,
    theme::{format_countdown, format_relative_time, os_label, Palette},
    ui::{self, ButtonTone},
    views::devices::render_incoming_pair_card,
};
use clipnet_core::transport::OutboundPairState;
use gpui::{div, img, prelude::*, px, AnyElement, Context};

pub fn render_pairs_popover(
    view: &MainView,
    p: Palette,
    cx: &mut Context<MainView>,
) -> Option<AnyElement> {
    let (open, pairs, disabled) = {
        let d = view.desktop.read(cx);
        (d.pairs_menu_open, d.pairs.clone(), d.busy || d.demo)
    };
    if !open {
        return None;
    }
    let now = ui::now_ms();
    let d_bg = view.desktop.clone();
    let d_close = view.desktop.clone();
    let d_close2 = view.desktop.clone();
    let d_dev = view.desktop.clone();

    Some(
        div()
            .id("pairs-popover-layer")
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("pairs-popover-dismiss")
                    .absolute()
                    .inset_0()
                    .on_click(move |_, _, cx| {
                        d_bg.update(cx, |d, _| d.pairs_menu_open = false);
                        Desktop::notify_window(&d_bg, cx);
                    }),
            )
            .child(
                div()
                    .id("pairs-popover-card")
                    .occlude()
                    .absolute()
                    .top(px(52.))
                    .right(px(280.))
                    .w(px(420.))
                    .rounded_2xl()
                    .bg(p.panel)
                    .border_1()
                    .border_color(p.border_strong)
                    .shadow_lg()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(icons::icon("key-round", 16.0, p.accent))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(p.text)
                                            .child(format!(
                                                "Pending Pair Requests ({})",
                                                pairs.len()
                                            )),
                                    ),
                            )
                            .child(ui::icon_button(
                                "pairs-pop-x",
                                "x",
                                p.subtle,
                                None,
                                false,
                                p,
                                move |_, cx| {
                                    d_close.update(cx, |d, _| d.pairs_menu_open = false);
                                    Desktop::notify_window(&d_close, cx);
                                },
                            )),
                    )
                    .child(if pairs.is_empty() {
                        div()
                            .p_5()
                            .rounded_xl()
                            .border_1()
                            .border_dashed()
                            .border_color(p.border_strong)
                            .text_xs()
                            .text_color(p.muted)
                            .flex()
                            .justify_center()
                            .child("No pending pairing requests right now.")
                            .into_any_element()
                    } else {
                        div()
                            .id("pairs-pop-list")
                            .max_h(px(360.))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_2p5()
                            .children(pairs.iter().map(|pair| {
                                render_incoming_pair_card(
                                    &view.desktop,
                                    pair,
                                    true,
                                    disabled,
                                    now,
                                    p,
                                )
                            }))
                            .into_any_element()
                    })
                    .child(
                        div()
                            .pt_2p5()
                            .border_t_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(ui::button(
                                "pairs-open-dev-btn",
                                "Open Devices Tab",
                                ButtonTone::Ghost,
                                false,
                                p,
                                move |_, cx| {
                                    d_dev.update(cx, |d, _| {
                                        d.tab = 1;
                                        d.pairs_menu_open = false;
                                    });
                                    Desktop::notify_window(&d_dev, cx);
                                },
                            ))
                            .child(ui::button(
                                "pairs-close-btn",
                                "Close",
                                ButtonTone::Secondary,
                                false,
                                p,
                                move |_, cx| {
                                    d_close2.update(cx, |d, _| d.pairs_menu_open = false);
                                    Desktop::notify_window(&d_close2, cx);
                                },
                            )),
                    ),
            )
            .into_any_element(),
    )
}

pub fn render_health_popover(
    view: &MainView,
    p: Palette,
    cx: &mut Context<MainView>,
) -> Option<AnyElement> {
    let (open, cb) = {
        let d = view.desktop.read(cx);
        (d.health_popover_open, d.snapshot.clipboard_health.clone())
    };
    if !open {
        return None;
    }
    let now = ui::now_ms();
    let (status_label, status_fg, status_bg) = match cb.status {
        clipnet_core::clipboard::HealthLevel::Healthy => ("HEALTHY", p.success, p.success_bg),
        clipnet_core::clipboard::HealthLevel::Degraded => ("DEGRADED", p.warning, p.warning_bg),
        clipnet_core::clipboard::HealthLevel::Error => ("ERROR", p.danger, p.danger_bg),
    };
    let last_capture = cb
        .last_capture_ms
        .map_or("None yet".into(), |ts| format_relative_time(ts, now));

    let d_bg = view.desktop.clone();
    let d_logs = view.desktop.clone();
    let d_close = view.desktop.clone();

    Some(
        div()
            .id("health-popover-layer")
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("health-popover-dismiss")
                    .absolute()
                    .inset_0()
                    .on_click(move |_, _, cx| {
                        d_bg.update(cx, |d, _| d.health_popover_open = false);
                        Desktop::notify_window(&d_bg, cx);
                    }),
            )
            .child(
                div()
                    .id("health-popover-card")
                    .occlude()
                    .absolute()
                    .top(px(52.))
                    .right(px(190.))
                    .w(px(330.))
                    .rounded_2xl()
                    .bg(p.panel)
                    .border_1()
                    .border_color(p.border_strong)
                    .shadow_lg()
                    .p_3p5()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(icons::icon("activity", 14.0, p.accent))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(p.text)
                                            .child("Clipboard Engine Health"),
                                    ),
                            )
                            .child(ui::pill_badge(status_label, status_fg, status_bg)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(kv_row("Backend", cb.backend_name, p))
                            .child(kv_row("Session", cb.session_type, p))
                            .child(kv_row("Last Capture", last_capture, p))
                            .child(kv_row(
                                "Privacy Skipped",
                                cb.skipped_privacy_count.to_string(),
                                p,
                            )),
                    )
                    .child(
                        div()
                            .p_2()
                            .rounded_lg()
                            .bg(p.raised)
                            .text_xs()
                            .text_color(p.muted)
                            .child(cb.detail),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(ui::button(
                                "health-logs-btn",
                                "View Diagnostics Logs",
                                ButtonTone::Ghost,
                                false,
                                p,
                                move |_, cx| {
                                    d_logs.update(cx, |d, _| {
                                        d.tab = 3;
                                        d.health_popover_open = false;
                                    });
                                    Desktop::notify_window(&d_logs, cx);
                                },
                            ))
                            .child(ui::button(
                                "health-close-btn",
                                "Close",
                                ButtonTone::Secondary,
                                false,
                                p,
                                move |_, cx| {
                                    d_close.update(cx, |d, _| d.health_popover_open = false);
                                    Desktop::notify_window(&d_close, cx);
                                },
                            )),
                    ),
            )
            .into_any_element(),
    )
}

pub fn render_outbound_pair_modal(
    view: &MainView,
    p: Palette,
    cx: &mut Context<MainView>,
) -> Option<AnyElement> {
    let (session, dismissed, disabled) = {
        let d = view.desktop.read(cx);
        (
            d.outbound.clone(),
            d.outbound_modal_dismissed,
            d.busy || d.demo,
        )
    };
    let session = session?;
    if dismissed
        || !matches!(
            session.state,
            OutboundPairState::WaitingApproval
                | OutboundPairState::PinRequired
                | OutboundPairState::Verifying
                | OutboundPairState::Failed
        )
    {
        return None;
    }

    let now = ui::now_ms();
    let countdown = format_countdown(session.expires_at_ms, now);
    let sid = session.session_id;
    let d_cancel = view.desktop.clone();
    let d_cancel2 = view.desktop.clone();
    let d_verify = view.desktop.clone();
    let d_close = view.desktop.clone();
    let pin_input = view.pair_pin_input.clone();

    let title = match session.state {
        OutboundPairState::WaitingApproval => "Waiting for Remote Approval",
        OutboundPairState::Failed => "Pairing Failed",
        _ => "Enter 6-Digit Pairing PIN",
    };

    Some(
        div()
            .id("outbound-pair-backdrop")
            .absolute()
            .inset_0()
            .bg(p.overlay)
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .child(
                ui::card(p)
                    .w(px(390.))
                    .p_5()
                    .shadow_lg()
                    .border_color(p.border_strong)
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
                                    .text_base()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_full()
                                    .bg(p.raised)
                                    .text_xs()
                                    .text_color(p.muted)
                                    .child(icons::icon("clock", 12.0, p.muted))
                                    .child(countdown),
                            ),
                    )
                    .child(
                        div()
                            .px_2p5()
                            .py_1p5()
                            .rounded_lg()
                            .bg(p.raised)
                            .text_xs()
                            .text_color(p.muted)
                            .child(format!(
                                "{} ({}) · FP: {}",
                                session.target_name,
                                os_label(&session.target_os),
                                session.target_fingerprint
                            )),
                    )
                    .when(session.state == OutboundPairState::WaitingApproval, |this| {
                        this.child(
                            div()
                                .p_4()
                                .rounded_xl()
                                .bg(p.selected)
                                .border_1()
                                .border_color(p.accent.opacity(0.35))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap_2()
                                .child(icons::icon("key-round", 24.0, p.accent))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(p.text)
                                        .child(format!(
                                            "Request sent to {}",
                                            session.target_name
                                        )),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.muted)
                                        .child(format!(
                                            "Open Pair Requests on {} and choose Require PIN.",
                                            session.target_name
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .child(ui::button(
                                    "outbound-cancel-btn",
                                    "Cancel Request",
                                    ButtonTone::Secondary,
                                    disabled,
                                    p,
                                    move |_, cx| {
                                        Desktop::execute(
                                            &d_cancel,
                                            Job::CancelPair(sid),
                                            false,
                                            cx,
                                        );
                                    },
                                )),
                        )
                    })
                    .when(
                        matches!(
                            session.state,
                            OutboundPairState::PinRequired | OutboundPairState::Verifying
                        ),
                        |this| {
                            this.child(
                                div().text_xs().text_color(p.muted).child(format!(
                                    "{} requested PIN verification. Enter the 6-digit PIN shown in its Pair Requests menu:",
                                    session.target_name
                                )),
                            )
                            .child(view.pair_pin_input.clone())
                            .when_some(session.message.clone(), |el, msg| {
                                el.child(div().text_xs().text_color(p.danger).child(msg))
                            })
                            .child(
                                div()
                                    .flex()
                                    .justify_end()
                                    .gap_2()
                                    .child(ui::button(
                                        "outbound-pin-cancel-btn",
                                        "Cancel",
                                        ButtonTone::Secondary,
                                        disabled,
                                        p,
                                        move |_, cx| {
                                            Desktop::execute(
                                                &d_cancel2,
                                                Job::CancelPair(sid),
                                                false,
                                                cx,
                                            );
                                        },
                                    ))
                                    .child(ui::button(
                                        "outbound-pin-verify-btn",
                                        if session.state == OutboundPairState::Verifying {
                                            "Verifying..."
                                        } else {
                                            "Verify & Pair"
                                        },
                                        ButtonTone::Primary,
                                        disabled
                                            || session.state == OutboundPairState::Verifying,
                                        p,
                                        move |_, cx| {
                                            let pin = pin_input.read(cx).value().trim().to_owned();
                                            if pin.is_empty() {
                                                Desktop::push_toast(
                                                    &d_verify,
                                                    ToastLevel::Error,
                                                    "Pairing PIN",
                                                    "Enter the 6-digit PIN shown on the remote device",
                                                    false,
                                                    std::time::Duration::from_secs(4),
                                                    cx,
                                                );
                                            } else {
                                                Desktop::execute(
                                                    &d_verify,
                                                    Job::VerifyPin(sid, pin),
                                                    false,
                                                    cx,
                                                );
                                            }
                                        },
                                    )),
                            )
                        },
                    )
                    .when(session.state == OutboundPairState::Failed, |this| {
                        this.child(
                            div()
                                .p_2p5()
                                .rounded_lg()
                                .bg(p.danger_bg)
                                .text_xs()
                                .text_color(p.danger)
                                .child(
                                    session
                                        .message
                                        .unwrap_or_else(|| "Pairing failed or expired.".into()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .child(ui::button(
                                    "outbound-failed-close-btn",
                                    "Close",
                                    ButtonTone::Secondary,
                                    false,
                                    p,
                                    move |_, cx| {
                                        d_close.update(cx, |d, _| {
                                            d.outbound_modal_dismissed = true;
                                            d.outbound = None;
                                        });
                                        Desktop::notify_window(&d_close, cx);
                                    },
                                )),
                        )
                    }),
            )
            .into_any_element(),
    )
}

pub fn render_form_modal(
    view: &MainView,
    p: Palette,
    cx: &mut Context<MainView>,
) -> Option<AnyElement> {
    let d = view.desktop.read(cx);
    let form = d.form.as_ref()?;
    let disabled = d.busy || d.demo;
    let title = form.title;
    let note = form.note.clone();
    let submit_label = form.submit_label;
    let aux_label = form.aux_label;
    let can_test = form.can_test;
    let has_fp = form.detected_fingerprint.is_some();
    let qr = form.qr_image.clone();
    let kind = form.kind;
    let copied = d.copied_key.as_deref() == Some("qr_uri");

    if kind == FormKind::QrModal {
        let share_input = form
            .fields
            .iter()
            .find(|f| f.key == "share_uri")
            .and_then(|f| match &f.widget {
                FieldWidget::Text { input, .. } => Some(input.clone()),
                _ => None,
            });
        let import_input =
            form.fields
                .iter()
                .find(|f| f.key == "import_uri")
                .and_then(|f| match &f.widget {
                    FieldWidget::Text { input, .. } => Some(input.clone()),
                    _ => None,
                });
        let share_val = form.value("share_uri", cx);
        let d_close = view.desktop.clone();
        let d_copy = view.desktop.clone();
        let d_imp = view.desktop.clone();

        return Some(
            div()
                .id("qr-modal-backdrop")
                .absolute()
                .inset_0()
                .bg(p.overlay)
                .flex()
                .items_center()
                .justify_center()
                .p_4()
                .child(
                    ui::card(p)
                        .w(px(460.))
                        .p_5()
                        .shadow_lg()
                        .border_color(p.border_strong)
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_base()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(p.text)
                                        .child(title),
                                )
                                .child(ui::icon_button(
                                    "qr-modal-x",
                                    "x",
                                    p.subtle,
                                    None,
                                    false,
                                    p,
                                    move |_, cx| {
                                        d_close.update(cx, |d, _| d.form = None);
                                        Desktop::notify_window(&d_close, cx);
                                    },
                                )),
                        )
                        .child(
                            div()
                                .p_4()
                                .rounded_xl()
                                .bg(p.input_bg)
                                .border_1()
                                .border_color(p.border)
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap_3()
                                .when_some(qr, |el, image| {
                                    el.child(
                                        div()
                                            .p_2()
                                            .rounded_xl()
                                            .bg(gpui::white())
                                            .child(img(image).size(px(176.))),
                                    )
                                })
                                .child(div().text_xs().text_color(p.muted).child(note))
                                .child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .when_some(share_input, |el, inp| {
                                            el.child(div().flex_1().child(inp))
                                        })
                                        .child(ui::button_with_icon(
                                            "qr-copy-uri-btn",
                                            if copied { "check" } else { "copy" },
                                            if copied { "Copied" } else { "Copy" },
                                            ButtonTone::Primary,
                                            disabled,
                                            p,
                                            move |_, cx| {
                                                Desktop::flash_copied(&d_copy, "qr_uri", cx);
                                                Desktop::execute(
                                                    &d_copy,
                                                    Job::CopyText(share_val.clone()),
                                                    false,
                                                    cx,
                                                );
                                            },
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .pt_3()
                                .border_t_1()
                                .border_color(p.border)
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(icons::icon("link", 14.0, p.accent))
                                        .child("Import Hub or Relay Invite URI from another device"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .when_some(import_input.clone(), |el, inp| {
                                            el.child(div().flex_1().child(inp))
                                        })
                                        .child(ui::button(
                                            "qr-import-btn",
                                            "Import",
                                            ButtonTone::Secondary,
                                            disabled,
                                            p,
                                            move |_, cx| {
                                                let uri = import_input
                                                    .as_ref()
                                                    .map(|i| i.read(cx).value().trim().to_owned())
                                                    .unwrap_or_default();
                                                if uri.is_empty() {
                                                    Desktop::push_toast(
                                                        &d_imp,
                                                        ToastLevel::Error,
                                                        "Import Failed",
                                                        "Paste a clipnet://hub?... or clipnet://relay?... URI",
                                                        false,
                                                        std::time::Duration::from_secs(4),
                                                        cx,
                                                    );
                                                } else {
                                                    Desktop::execute(
                                                        &d_imp,
                                                        Job::Import(uri),
                                                        true,
                                                        cx,
                                                    );
                                                }
                                            },
                                        )),
                                ),
                        ),
                )
                .into_any_element(),
        );
    }

    let field_rows: Vec<AnyElement> = form
        .fields
        .iter()
        .map(|field| {
            let key = field.key;
            let label = field.label;
            match &field.widget {
                FieldWidget::Text { input, browse } => {
                    let d_browse = view.desktop.clone();
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(p.muted)
                                .child(label),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().flex_1().child(input.clone()))
                                .when(*browse, |el| {
                                    el.child(ui::button_with_icon(
                                        gpui::SharedString::from(format!("browse-{key}")),
                                        "folder-open",
                                        "Browse",
                                        ButtonTone::Secondary,
                                        disabled,
                                        p,
                                        move |_, cx| {
                                            Desktop::execute(
                                                &d_browse,
                                                Job::Browse { field: key.into() },
                                                false,
                                                cx,
                                            );
                                        },
                                    ))
                                }),
                        )
                        .into_any_element()
                }
                FieldWidget::Checkbox { checked } => {
                    let d_chk = view.desktop.clone();
                    ui::checkbox(
                        gpui::SharedString::from(format!("chk-{key}")),
                        label,
                        *checked,
                        disabled,
                        p,
                        move |_, cx| {
                            d_chk.update(cx, |d, _| {
                                if let Some(form) = &mut d.form {
                                    form.toggle_checkbox(key);
                                }
                            });
                            Desktop::notify_window(&d_chk, cx);
                        },
                    )
                    .into_any_element()
                }
                FieldWidget::Choice {
                    options,
                    dynamic_options,
                    selected,
                } => {
                    let all_options: Vec<String> = if options.is_empty() {
                        dynamic_options.clone()
                    } else {
                        options.iter().map(|s| (*s).to_owned()).collect()
                    };
                    let d_choice = view.desktop.clone();
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(p.muted)
                                .child(label),
                        )
                        .child(div().flex().flex_wrap().gap_1p5().children(
                            all_options.into_iter().enumerate().map(|(oi, option)| {
                                let active = option == *selected;
                                let d_c = d_choice.clone();
                                let val = option.clone();
                                div()
                                    .id(("opt", oi))
                                    .px_2p5()
                                    .py_1p5()
                                    .rounded_lg()
                                    .border_1()
                                    .border_color(if active { p.accent } else { p.border_strong })
                                    .bg(if active { p.selected } else { p.input_bg })
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(if active { p.accent } else { p.muted })
                                    .cursor_pointer()
                                    .on_click(move |_, _, cx| {
                                        d_c.update(cx, |d, _| {
                                            if let Some(form) = &mut d.form {
                                                form.set_choice(key, val.clone());
                                            }
                                        });
                                        Desktop::notify_window(&d_c, cx);
                                    })
                                    .child(option)
                            }),
                        ))
                        .into_any_element()
                }
            }
        })
        .collect();

    let d_close_x = view.desktop.clone();
    let d_close_btn = view.desktop.clone();
    let d_submit = view.desktop.clone();
    let d_aux = view.desktop.clone();
    let d_test = view.desktop.clone();
    let d_pin_fp = view.desktop.clone();

    Some(
        div()
            .id("modal-backdrop")
            .absolute()
            .inset_0()
            .bg(p.overlay)
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .child(
                ui::card(p)
                    .w(px(540.))
                    .max_h(px(620.))
                    .shadow_lg()
                    .border_color(p.border_strong)
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_5()
                            .py_3p5()
                            .border_b_1()
                            .border_color(p.border)
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child(title),
                            )
                            .child(ui::icon_button(
                                "modal-x",
                                "x",
                                p.subtle,
                                None,
                                false,
                                p,
                                move |_, cx| {
                                    d_close_x.update(cx, |d, _| {
                                        d.form = None;
                                        d.confirmation = None;
                                    });
                                    Desktop::notify_window(&d_close_x, cx);
                                },
                            )),
                    )
                    .child(
                        div()
                            .id("modal-body")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&view.modal_scroll)
                            .p_5()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .when_some(qr, |el, image| {
                                el.child(
                                    div()
                                        .flex()
                                        .justify_center()
                                        .p_3()
                                        .rounded_xl()
                                        .bg(gpui::white())
                                        .child(img(image).size(px(190.))),
                                )
                            })
                            .children(field_rows)
                            .when(!note.is_empty(), |el| {
                                el.child(
                                    div()
                                        .p_2p5()
                                        .rounded_lg()
                                        .bg(p.input_bg)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_xs()
                                        .text_color(p.muted)
                                        .child(note),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .px_5()
                            .py_3p5()
                            .border_t_1()
                            .border_color(p.border)
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .when_some(aux_label, |el, label| {
                                        el.child(ui::button(
                                            "modal-aux",
                                            label,
                                            ButtonTone::Secondary,
                                            disabled,
                                            p,
                                            move |_, cx| match kind {
                                                FormKind::Hub => {
                                                    let secret = d_aux
                                                        .read(cx)
                                                        .form
                                                        .as_ref()
                                                        .map(|f| f.value("secret", cx))
                                                        .unwrap_or_default();
                                                    Desktop::execute(
                                                        &d_aux,
                                                        Job::CopyText(secret),
                                                        false,
                                                        cx,
                                                    );
                                                }
                                                FormKind::Profile { mode: 2, .. } => {
                                                    d_aux.update(cx, |d, cx| {
                                                        let code =
                                                            d.engine.generate_new_room_code();
                                                        if let Some(form) = &mut d.form {
                                                            form.set_text_value(
                                                                "secret", &code, cx,
                                                            );
                                                        }
                                                    });
                                                    Desktop::notify_window(&d_aux, cx);
                                                }
                                                _ => {}
                                            },
                                        ))
                                    })
                                    .when(can_test, |el| {
                                        el.child(ui::button_with_icon(
                                            "modal-test",
                                            "play",
                                            "Test",
                                            ButtonTone::Secondary,
                                            disabled,
                                            p,
                                            move |_, cx| {
                                                let parsed = d_test
                                                    .read(cx)
                                                    .form
                                                    .as_ref()
                                                    .ok_or("No form".into())
                                                    .and_then(|f| f.profile(cx));
                                                match parsed {
                                                    Ok(profile) => Desktop::execute(
                                                        &d_test,
                                                        Job::TestProfile(profile),
                                                        false,
                                                        cx,
                                                    ),
                                                    Err(err) => {
                                                        d_test.update(cx, |d, _| {
                                                            if let Some(f) = &mut d.form {
                                                                f.note = err;
                                                            }
                                                        });
                                                        Desktop::notify_window(&d_test, cx);
                                                    }
                                                }
                                            },
                                        ))
                                    })
                                    .when(has_fp, |el| {
                                        el.child(ui::button_with_icon(
                                            "modal-pin-fp",
                                            "shield-check",
                                            "Apply TLS FP",
                                            ButtonTone::Primary,
                                            disabled,
                                            p,
                                            move |_, cx| {
                                                d_pin_fp.update(cx, |d, cx| {
                                                    if let Some(form) = &mut d.form {
                                                        if let Some(fp) =
                                                            form.detected_fingerprint.clone()
                                                        {
                                                            form.set_text_value(
                                                                "fingerprint",
                                                                &fp,
                                                                cx,
                                                            );
                                                            form.note =
                                                                "Fingerprint applied. Save to keep it."
                                                                    .into();
                                                        }
                                                    }
                                                });
                                                Desktop::notify_window(&d_pin_fp, cx);
                                            },
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(ui::button(
                                        "modal-cancel",
                                        "Cancel",
                                        ButtonTone::Secondary,
                                        false,
                                        p,
                                        move |_, cx| {
                                            d_close_btn.update(cx, |d, _| {
                                                d.form = None;
                                                d.confirmation = None;
                                            });
                                            Desktop::notify_window(&d_close_btn, cx);
                                        },
                                    ))
                                    .child(ui::button(
                                        "modal-submit",
                                        submit_label,
                                        ButtonTone::Primary,
                                        disabled,
                                        p,
                                        move |_, cx| {
                                            Desktop::submit_form(&d_submit, cx);
                                        },
                                    )),
                            ),
                    ),
            )
            .into_any_element(),
    )
}

pub fn render_toast_stack(
    view: &MainView,
    p: Palette,
    cx: &mut Context<MainView>,
) -> Option<AnyElement> {
    let toasts = view.desktop.read(cx).toasts.clone();
    if toasts.is_empty() {
        return None;
    }

    Some(
        div()
            .id("toast-stack")
            .absolute()
            .bottom_4()
            .right_4()
            .w(px(330.))
            .flex()
            .flex_col()
            .gap_2()
            .children(toasts.into_iter().map(|toast| {
                let tid = toast.id;
                let (icon_name, color) = match toast.level {
                    ToastLevel::Success => ("check-circle", p.success),
                    ToastLevel::Error => ("alert-circle", p.danger),
                    ToastLevel::Info => ("info", p.accent),
                };
                let d_dismiss = view.desktop.clone();
                let d_action = view.desktop.clone();
                div()
                    .occlude()
                    .p_3()
                    .rounded_xl()
                    .bg(p.panel)
                    .border_1()
                    .border_color(color.opacity(0.45))
                    .shadow_lg()
                    .flex()
                    .items_start()
                    .gap_2p5()
                    .child(icons::icon(icon_name, 16.0, color))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child(toast.title),
                            )
                            .child(div().text_xs().text_color(p.muted).child(toast.message))
                            .when(toast.open_pairs, |this| {
                                this.child(div().mt_1().flex().child(ui::button(
                                    ("toast-act", tid.as_u128() as usize),
                                    "Review Request",
                                    ButtonTone::Secondary,
                                    false,
                                    p,
                                    move |_, cx| {
                                        d_action.update(cx, |d, _| {
                                            d.pairs_menu_open = true;
                                            d.toasts.retain(|t| t.id != tid);
                                        });
                                        Desktop::notify_window(&d_action, cx);
                                    },
                                )))
                            }),
                    )
                    .child(ui::icon_button(
                        ("toast-x", tid.as_u128() as usize),
                        "x",
                        p.subtle,
                        None,
                        false,
                        p,
                        move |_, cx| {
                            d_dismiss.update(cx, |d, _| d.toasts.retain(|t| t.id != tid));
                            Desktop::notify_window(&d_dismiss, cx);
                        },
                    ))
            }))
            .into_any_element(),
    )
}

fn kv_row(label: &'static str, value: String, p: Palette) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .text_xs()
        .child(div().text_color(p.muted).child(label))
        .child(
            div()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(p.text)
                .child(value),
        )
        .into_any_element()
}
