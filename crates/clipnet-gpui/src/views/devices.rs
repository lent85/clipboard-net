use crate::{
    app::{Desktop, MainView},
    forms::{self, FormKind},
    icons,
    jobs::Job,
    theme::{format_bytes, format_countdown, os_label, Palette},
    ui::{self, ButtonTone},
};
use clipnet_core::{
    config::SyncDirection,
    transport::p2p_server::{IncomingPairStatus, IncomingPairUi, PairResponseAction},
};
use gpui::{div, prelude::*, px, AnyElement, Context, Entity};

fn os_icon(os: &str, p: Palette) -> AnyElement {
    let is_win = os.to_ascii_lowercase().contains("win");
    icons::icon(
        if is_win { "monitor" } else { "laptop" },
        16.0,
        if is_win { p.sky } else { p.orange },
    )
    .into_any_element()
}

fn two_column_rows(cards: Vec<AnyElement>) -> Vec<AnyElement> {
    let mut rows = Vec::new();
    let mut iter = cards.into_iter();
    while let Some(first) = iter.next() {
        let second = iter.next();
        rows.push(
            div()
                .flex()
                .gap_3()
                .child(div().flex_1().min_w_0().child(first))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .when_some(second, |this, card| this.child(card)),
                )
                .into_any_element(),
        );
    }
    rows
}

pub fn render_incoming_pair_card(
    desktop: &Entity<Desktop>,
    pair: &IncomingPairUi,
    compact: bool,
    disabled: bool,
    now_ms: i64,
    p: Palette,
) -> AnyElement {
    let rid = pair.request_id;
    let countdown = format_countdown(pair.expires_at_ms, now_ms);
    let spaced_pin = if pair.pin.len() >= 6 {
        format!("{} {}", &pair.pin[..3], &pair.pin[3..])
    } else {
        pair.pin.clone()
    };
    let d_pin = desktop.clone();
    let d_rej = desktop.clone();

    div()
        .rounded_2xl()
        .border_1()
        .border_color(p.accent.opacity(0.45))
        .bg(p.selected)
        .p(if compact { px(14.) } else { px(16.) })
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap_2p5()
                        .min_w_0()
                        .child(
                            div()
                                .size_9()
                                .flex_shrink_0()
                                .rounded_xl()
                                .bg(p.accent_bg)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icons::icon("key-round", 16.0, p.accent_fg)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(p.text)
                                        .truncate()
                                        .child(format!(
                                            "{} ({})",
                                            pair.device_name,
                                            os_label(&pair.os)
                                        )),
                                )
                                .child(div().text_xs().text_color(p.muted).truncate().child(
                                    format!("IP: {} · FP: {}", pair.remote_addr, pair.fingerprint),
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .px_2()
                        .py_0p5()
                        .rounded_full()
                        .bg(p.input_bg)
                        .border_1()
                        .border_color(p.accent.opacity(0.35))
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(p.accent)
                        .child(icons::icon("clock", 12.0, p.accent))
                        .child(countdown),
                ),
        )
        .child(if pair.status == IncomingPairStatus::PinIssued {
            div()
                .flex()
                .flex_col()
                .gap_2p5()
                .child(
                    div()
                        .p_3()
                        .rounded_xl()
                        .bg(p.input_bg)
                        .border_1()
                        .border_color(p.accent.opacity(0.4))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(p.muted)
                                .child(format!(
                                    "SHARE THIS 6-DIGIT PIN WITH {}",
                                    pair.device_name.to_uppercase()
                                )),
                        )
                        .child(
                            div()
                                .text_2xl()
                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                .text_color(p.accent)
                                .child(spaced_pin),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.muted)
                                .child("Waiting for remote device to enter PIN..."),
                        )
                        .child(ui::button_with_icon(
                            ("in-pair-rej", rid.as_u128() as usize),
                            "x",
                            "Reject",
                            ButtonTone::Secondary,
                            disabled,
                            p,
                            move |_, cx| {
                                Desktop::execute(
                                    &d_rej,
                                    Job::PairResponse(rid, PairResponseAction::Reject),
                                    false,
                                    cx,
                                );
                            },
                        )),
                )
                .into_any_element()
        } else {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child("Issue a 6-digit PIN to verify."),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(ui::button_with_icon(
                            ("in-pair-pin", rid.as_u128() as usize),
                            "key-round",
                            "Require PIN",
                            ButtonTone::Primary,
                            disabled,
                            p,
                            move |_, cx| {
                                Desktop::execute(
                                    &d_pin,
                                    Job::PairResponse(rid, PairResponseAction::RequirePin),
                                    false,
                                    cx,
                                );
                            },
                        ))
                        .child(ui::button_with_icon(
                            ("in-pair-rej", rid.as_u128() as usize),
                            "x",
                            "Reject",
                            ButtonTone::Secondary,
                            disabled,
                            p,
                            move |_, cx| {
                                Desktop::execute(
                                    &d_rej,
                                    Job::PairResponse(rid, PairResponseAction::Reject),
                                    false,
                                    cx,
                                );
                            },
                        )),
                )
                .into_any_element()
        })
        .into_any_element()
}

pub fn render_devices_view(view: &MainView, p: Palette, cx: &mut Context<MainView>) -> AnyElement {
    let d = view.desktop.read(cx);
    let disabled = d.busy || d.demo;
    let snap = &d.snapshot;
    let pairs = d.pairs.clone();
    let now = ui::now_ms();
    let desktop_ping = view.desktop.clone();
    let desktop_pair = view.desktop.clone();
    let pair_addr_input = view.pair_address_input.clone();

    let trusted_ids: std::collections::HashSet<_> =
        snap.trusted_peers.iter().map(|tp| tp.device_id).collect();
    let transient_peers: Vec<_> = snap
        .active_peers
        .iter()
        .filter(|ap| !trusted_ids.contains(&ap.device_id))
        .collect();

    let mut device_cards = Vec::new();
    for ap in &transient_peers {
        device_cards.push(
            ui::card(p)
                .p_4()
                .border_color(p.success.opacity(0.35))
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .size_9()
                                .rounded_xl()
                                .bg(p.raised)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(os_icon(&ap.os, p)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .min_w_0()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(div().size_2().rounded_full().bg(p.success))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(p.text)
                                                .truncate()
                                                .child(ap.device_name.clone()),
                                        )
                                        .child(
                                            div()
                                                .px_1p5()
                                                .rounded_sm()
                                                .bg(p.raised)
                                                .text_xs()
                                                .text_color(p.muted)
                                                .child(os_label(&ap.os).to_owned()),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_xs()
                                        .text_color(p.muted)
                                        .child(ui::pill_badge(
                                            ap.transport_kind.clone(),
                                            p.accent,
                                            p.selected,
                                        ))
                                        .child(ap.channel_label.clone())
                                        .when_some(ap.rtt_ms, |this, rtt| {
                                            this.child(format!("{rtt} ms"))
                                        }),
                                ),
                        ),
                )
                .child(
                    div()
                        .pt_2p5()
                        .border_t_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_xs()
                        .text_color(p.subtle)
                        .child(format!(
                            "FP: {}",
                            if ap.fingerprint.is_empty() {
                                "Hub Session"
                            } else {
                                &ap.fingerprint
                            }
                        ))
                        .child(format!(
                            "↑ {} · ↓ {}",
                            format_bytes(ap.tx_bytes),
                            format_bytes(ap.rx_bytes)
                        )),
                )
                .into_any_element(),
        );
    }

    for tp in &snap.trusted_peers {
        let active = snap
            .active_peers
            .iter()
            .find(|ap| ap.device_id == tp.device_id);
        let lan_status = snap
            .lan_peer_statuses
            .iter()
            .find(|st| st.profile_id == tp.device_id);
        let peer_id = tp.device_id;
        let muted = tp.muted;
        let dir_override = tp.direction_override;
        let dir_label = match dir_override {
            None => "Global Mode",
            Some(SyncDirection::Bidirectional) => "Bidirectional",
            Some(SyncDirection::SendOnly) => "Send Only",
            Some(SyncDirection::ReceiveOnly) => "Receive Only",
            Some(SyncDirection::Paused) => "Paused",
        };
        let d_reconn = view.desktop.clone();
        let d_mute = view.desktop.clone();
        let d_opts = view.desktop.clone();
        let d_revoke = view.desktop.clone();

        device_cards.push(
            ui::card(p)
                .p_4()
                .border_color(if active.is_some() {
                    p.success.opacity(0.35)
                } else {
                    p.border
                })
                .flex()
                .flex_col()
                .gap_2p5()
                .child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2p5()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .size_9()
                                        .flex_shrink_0()
                                        .rounded_xl()
                                        .bg(p.raised)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(os_icon(&tp.os, p)),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .child(div().size_2().rounded_full().bg(
                                                    if active.is_some() {
                                                        p.success
                                                    } else {
                                                        p.subtle
                                                    },
                                                ))
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_color(p.text)
                                                        .truncate()
                                                        .child(tp.device_name.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .px_1p5()
                                                        .rounded_sm()
                                                        .bg(p.raised)
                                                        .text_xs()
                                                        .text_color(p.muted)
                                                        .child(os_label(&tp.os).to_owned()),
                                                ),
                                        )
                                        .child(match active {
                                            Some(ap) => div()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .text_xs()
                                                .text_color(p.muted)
                                                .child(ui::pill_badge(
                                                    ap.transport_kind.clone(),
                                                    p.success,
                                                    p.success_bg,
                                                ))
                                                .when_some(ap.rtt_ms, |this, rtt| {
                                                    this.child(format!("{rtt} ms"))
                                                })
                                                .into_any_element(),
                                            None => {
                                                let state =
                                                    match lan_status.map(|s| s.state.as_str()) {
                                                        Some("reconnecting") => "Reconnecting",
                                                        Some("connecting") => "Connecting",
                                                        _ => "Offline",
                                                    };
                                                let saved = tp
                                                    .last_addr
                                                    .as_deref()
                                                    .map_or(String::new(), |addr| {
                                                        format!(" · Saved {addr}")
                                                    });
                                                div()
                                                    .text_xs()
                                                    .text_color(p.muted)
                                                    .truncate()
                                                    .child(format!("{state}{saved}"))
                                                    .into_any_element()
                                            }
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .flex_shrink_0()
                                .when(
                                    active.is_none() && !muted && snap.discovery_status.enabled,
                                    |this| {
                                        this.child(ui::button_with_icon(
                                            ("peer-reconn", peer_id.as_u128() as usize),
                                            "refresh-cw",
                                            "Reconnect",
                                            ButtonTone::Ghost,
                                            disabled,
                                            p,
                                            move |_, cx| {
                                                Desktop::execute(
                                                    &d_reconn,
                                                    Job::Reconnect(peer_id),
                                                    false,
                                                    cx,
                                                );
                                            },
                                        ))
                                    },
                                )
                                .child(ui::icon_button(
                                    ("peer-mute", peer_id.as_u128() as usize),
                                    if muted { "volume-x" } else { "volume-2" },
                                    if muted { p.warning } else { p.subtle },
                                    muted.then_some(p.warning_bg),
                                    disabled,
                                    p,
                                    move |_, cx| {
                                        Desktop::execute(
                                            &d_mute,
                                            Job::PeerSettings(peer_id, !muted, dir_override),
                                            false,
                                            cx,
                                        );
                                    },
                                ))
                                .child(ui::icon_button(
                                    ("peer-revoke", peer_id.as_u128() as usize),
                                    "trash",
                                    p.subtle,
                                    None,
                                    disabled,
                                    p,
                                    move |_, cx| {
                                        d_revoke.update(cx, |d, _| {
                                            d.confirmation = Some(Job::Revoke(peer_id));
                                            d.form = Some(forms::confirm(
                                                FormKind::Confirm,
                                                "Remove device trust?",
                                                "This device will need to pair again to sync.",
                                                "Unpair",
                                            ));
                                        });
                                        Desktop::notify_window(&d_revoke, cx);
                                    },
                                )),
                        ),
                )
                .when_some(
                    active
                        .is_none()
                        .then(|| lan_status.and_then(|s| s.last_error.clone()))
                        .flatten(),
                    |this, err| this.child(div().text_xs().text_color(p.warning).child(err)),
                )
                .child(
                    div()
                        .pt_2p5()
                        .border_t_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .text_xs()
                                .text_color(p.subtle)
                                .child(icons::icon("shield-check", 14.0, p.success))
                                .child(tp.fingerprint.clone()),
                        )
                        .child(ui::button(
                            ("peer-cfg", peer_id.as_u128() as usize),
                            dir_label,
                            ButtonTone::Secondary,
                            disabled,
                            p,
                            move |_, cx| {
                                d_opts.update(cx, |d, _| {
                                    d.form = Some(forms::peer(peer_id, muted, dir_override));
                                });
                                Desktop::notify_window(&d_opts, cx);
                            },
                        )),
                )
                .into_any_element(),
        );
    }

    let mut discovered_cards = Vec::new();
    for dp in &snap.discovered_peers {
        let already_trusted = trusted_ids.contains(&dp.device_id);
        let addr = dp.addrs.first().map(|host| {
            if host.contains(':') {
                format!("[{host}]:{}", dp.port)
            } else {
                format!("{host}:{}", dp.port)
            }
        });
        let primary_label = addr.clone().unwrap_or_else(|| format!(":{}", dp.port));
        let d_pair = view.desktop.clone();
        discovered_cards.push(
            div()
                .p_3()
                .rounded_xl()
                .bg(p.card_subtle)
                .border_1()
                .border_color(p.border)
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .min_w_0()
                        .flex_1()
                        .child(os_icon(&dp.os, p))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(p.text)
                                        .truncate()
                                        .child(dp.device_name.clone()),
                                )
                                .child(div().text_xs().text_color(p.muted).truncate().child(
                                    format!(
                                        "{primary_label} · via {}",
                                        dp.via.join("+").to_uppercase()
                                    ),
                                )),
                        ),
                )
                .child(if already_trusted {
                    ui::pill_badge("Paired", p.success, p.success_bg).into_any_element()
                } else if let Some(addr) = addr {
                    ui::button(
                        ("disc-pair", dp.device_id.as_u128() as usize),
                        "Pair",
                        ButtonTone::Primary,
                        disabled,
                        p,
                        move |_, cx| {
                            Desktop::execute(&d_pair, Job::Pair(addr.clone()), false, cx);
                        },
                    )
                    .into_any_element()
                } else {
                    div().into_any_element()
                })
                .into_any_element(),
        );
    }

    div()
        .id("devices-scroll")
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
                .when(!pairs.is_empty(), |this| {
                    this.child(
                        div()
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
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(p.text)
                                            .child(format!("Pending Pair Requests ({})", pairs.len())),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.muted)
                                            .child("Issue a 6-digit PIN or reject incoming request"),
                                    ),
                            )
                            .children(pairs.iter().map(|pair| {
                                render_incoming_pair_card(
                                    &view.desktop,
                                    pair,
                                    false,
                                    disabled,
                                    now,
                                    p,
                                )
                            })),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(ui::section_header(
                                    "Connected & Paired Devices",
                                    "Live transport route, latency RTT, traffic counters, and per-device sync controls.",
                                    p,
                                ))
                                .child(ui::button_with_icon(
                                    "ping-all-btn",
                                    "activity",
                                    "Ping All",
                                    ButtonTone::Secondary,
                                    disabled,
                                    p,
                                    move |_, cx| {
                                        Desktop::execute(&desktop_ping, Job::Ping, false, cx);
                                    },
                                )),
                        )
                        .child(if device_cards.is_empty() {
                            ui::card(p)
                                .p_6()
                                .border_dashed()
                                .child(ui::empty_state(
                                    "No devices paired or connected yet. Pair a nearby LAN device below or add a Hub / Relay profile in Connections.",
                                    p,
                                ))
                                .into_any_element()
                        } else {
                            div()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .children(two_column_rows(device_cards))
                                .into_any_element()
                        }),
                )
                .child(
                    ui::card(p)
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(icons::icon("radar", 16.0, p.accent))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(p.text)
                                                .child("Nearby LAN Radar (mDNS + UDP Broadcast)"),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(div().w(px(250.)).child(view.pair_address_input.clone()))
                                        .child(ui::button(
                                            "pair-by-addr-btn",
                                            "Pair IP",
                                            ButtonTone::Primary,
                                            disabled,
                                            p,
                                            move |_, cx| {
                                                let addr = pair_addr_input
                                                    .read(cx)
                                                    .value()
                                                    .trim()
                                                    .to_owned();
                                                if addr.is_empty() {
                                                    Desktop::push_toast(
                                                        &desktop_pair,
                                                        crate::app::ToastLevel::Error,
                                                        "Pairing",
                                                        "Enter an IP:Port address first",
                                                        false,
                                                        std::time::Duration::from_secs(4),
                                                        cx,
                                                    );
                                                } else {
                                                    Desktop::execute(
                                                        &desktop_pair,
                                                        Job::Pair(addr),
                                                        false,
                                                        cx,
                                                    );
                                                }
                                            },
                                        )),
                                ),
                        )
                        .child(if discovered_cards.is_empty() {
                            ui::empty_state(
                                if snap.discovery_status.enabled {
                                    "Scanning local network via mDNS & UDP broadcast..."
                                } else {
                                    "LAN Auto-Discovery is disabled in Connections."
                                },
                                p,
                            )
                        } else {
                            div()
                                .flex()
                                .flex_col()
                                .gap_2p5()
                                .children(two_column_rows(discovered_cards))
                                .into_any_element()
                        }),
                ),
        )
        .into_any_element()
}
