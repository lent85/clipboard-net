use crate::{
    app::{Desktop, MainView},
    forms::{self, FormKind},
    icons,
    jobs::Job,
    theme::Palette,
    ui::{self, ButtonTone},
};
use clipnet_core::config::ConnectionProfileKind;
use gpui::{div, prelude::*, px, AnyElement, Context};

pub fn render_connections_view(
    view: &MainView,
    p: Palette,
    cx: &mut Context<MainView>,
) -> AnyElement {
    let d = view.desktop.read(cx);
    let disabled = d.busy || d.demo;
    let snap = &d.snapshot;
    let cfg = &d.config;
    let local_ips = d.local_ips.clone();
    let copied_key = d.copied_key.clone();
    let test_results = d.profile_test_results.clone();
    let testing_id = d.testing_profile_id;

    let d_lan_toggle = view.desktop.clone();
    let d_lan_cfg = view.desktop.clone();
    let d_hub_toggle = view.desktop.clone();
    let d_hub_copy = view.desktop.clone();
    let d_hub_cfg = view.desktop.clone();
    let d_hub_qr = view.desktop.clone();
    let d_import = view.desktop.clone();
    let d_new = view.desktop.clone();

    let emb = &snap.embedded_hub;
    let lan_enabled = cfg.lan.enabled;
    let hub_running = emb.running;
    let next_hub_enabled = !cfg.embedded_hub.enabled;
    let hub_sec_copied = copied_key.as_deref() == Some("hub_sec");

    let lan_card = ui::card(p)
        .flex_1()
        .min_w_0()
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
                        .gap_2p5()
                        .min_w_0()
                        .child(
                            div()
                                .size_8()
                                .flex_shrink_0()
                                .rounded_lg()
                                .bg(p.selected)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icons::icon("network", 16.0, p.accent)),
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
                                        .child("LAN Auto-Discovery (P2P)"),
                                )
                                .child(div().text_xs().text_color(p.muted).truncate().child(
                                    "Zero-config mDNS + UDP beacon on local Wi-Fi/Ethernet",
                                )),
                        ),
                )
                .child(ui::toggle_pill(
                    "lan-quick-toggle",
                    if lan_enabled { "Enabled" } else { "Disabled" },
                    lan_enabled,
                    disabled,
                    p,
                    move |_, cx| {
                        Desktop::execute(
                            &d_lan_toggle,
                            Job::QuickToggleLan(!lan_enabled),
                            false,
                            cx,
                        );
                    },
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(ui::pill_badge(
                    "mDNS",
                    if snap.discovery_status.mdns_active {
                        p.success
                    } else {
                        p.subtle
                    },
                    if snap.discovery_status.mdns_active {
                        p.success_bg
                    } else {
                        p.raised
                    },
                ))
                .child(ui::pill_badge(
                    format!("UDP :{}", cfg.lan.udp_beacon_port),
                    if snap.discovery_status.udp_active {
                        p.success
                    } else {
                        p.subtle
                    },
                    if snap.discovery_status.udp_active {
                        p.success_bg
                    } else {
                        p.raised
                    },
                ))
                .child(ui::pill_badge(
                    format!("P2P :{}", cfg.lan.listen_port),
                    p.muted,
                    p.raised,
                )),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.muted)
                .child(snap.discovery_status.detail.clone()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .pb_3()
                .border_b_1()
                .border_color(p.border)
                .child(
                    div()
                        .text_xs()
                        .text_color(p.subtle)
                        .truncate()
                        .child(format!(
                            "Interface: {} · Docker filter: {}",
                            cfg.lan
                                .broadcast_interface
                                .as_deref()
                                .unwrap_or("Automatic"),
                            if cfg.lan.ignore_docker_interfaces {
                                "On"
                            } else {
                                "Off"
                            }
                        )),
                )
                .child(ui::button_with_icon(
                    "cfg-lan-btn",
                    "sliders",
                    "Configure LAN",
                    ButtonTone::Secondary,
                    disabled,
                    p,
                    move |_, cx| {
                        let pal = Desktop::current_palette(&d_lan_cfg, cx);
                        let cfg = d_lan_cfg.read(cx).config.clone();
                        let form = forms::lan(&cfg, pal, cx);
                        d_lan_cfg.update(cx, |d, _| d.form = Some(form));
                        Desktop::notify_window(&d_lan_cfg, cx);
                    },
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(p.subtle)
                        .child("THIS MACHINE IPs (CLICK TO COPY)"),
                )
                .child(if local_ips.is_empty() {
                    div()
                        .text_xs()
                        .text_color(p.subtle)
                        .child("No non-loopback IPv4 found")
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1p5()
                        .children(local_ips.into_iter().enumerate().map(|(idx, iface)| {
                            let ip = iface.ip.clone();
                            let ip_copy = ip.clone();
                            let is_vpn = iface.category.eq_ignore_ascii_case("vpn");
                            let is_copied = copied_key.as_deref() == Some(ip.as_str());
                            let d_ip = view.desktop.clone();
                            div()
                                .id(("local-ip-chip", idx))
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .px_2()
                                .py_1()
                                .rounded_lg()
                                .bg(p.input_bg)
                                .border_1()
                                .border_color(p.border_strong)
                                .hover(|s| s.border_color(p.accent.opacity(0.6)))
                                .cursor_pointer()
                                .text_xs()
                                .text_color(p.text)
                                .on_click(move |_, _, cx| {
                                    Desktop::flash_copied(&d_ip, ip_copy.clone(), cx);
                                    Desktop::execute(
                                        &d_ip,
                                        Job::CopyText(ip_copy.clone()),
                                        false,
                                        cx,
                                    );
                                })
                                .child(
                                    div()
                                        .px_1()
                                        .rounded_sm()
                                        .bg(if is_vpn { p.violet_bg } else { p.selected })
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(if is_vpn { p.violet } else { p.accent })
                                        .child(iface.category.to_uppercase()),
                                )
                                .child(ip)
                                .child(icons::icon(
                                    if is_copied { "check" } else { "copy" },
                                    12.0,
                                    if is_copied { p.success } else { p.subtle },
                                ))
                        }))
                        .into_any_element()
                }),
        );

    let hub_card = ui::card(p)
        .flex_1()
        .min_w_0()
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
                        .gap_2p5()
                        .min_w_0()
                        .child(
                            div()
                                .size_8()
                                .flex_shrink_0()
                                .rounded_lg()
                                .bg(p.violet_bg)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icons::icon("hard-drive", 16.0, p.violet)),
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
                                        .child("Embedded Hub Mode"),
                                )
                                .child(div().text_xs().text_color(p.muted).truncate().child(
                                    "Run a TLS Hub on this PC while participating as a client",
                                )),
                        ),
                )
                .child(ui::toggle_pill(
                    "hub-quick-toggle",
                    if hub_running { "Running" } else { "Start Hub" },
                    hub_running,
                    disabled,
                    p,
                    move |_, cx| {
                        Desktop::execute(
                            &d_hub_toggle,
                            Job::QuickToggleHub(next_hub_enabled),
                            false,
                            cx,
                        );
                    },
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(ui::pill_badge(
                    format!(
                        "Bind {}:{}",
                        cfg.embedded_hub.bind_addr, cfg.embedded_hub.port
                    ),
                    p.muted,
                    p.raised,
                ))
                .child(ui::pill_badge(
                    if cfg.embedded_hub.use_tls {
                        "Auto-TLS (wss://)"
                    } else {
                        "Plain WS (ws://)"
                    },
                    if cfg.embedded_hub.use_tls {
                        p.success
                    } else {
                        p.warning
                    },
                    if cfg.embedded_hub.use_tls {
                        p.success_bg
                    } else {
                        p.warning_bg
                    },
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .px_2p5()
                        .py_1p5()
                        .rounded_lg()
                        .bg(p.input_bg)
                        .border_1()
                        .border_color(p.border)
                        .text_xs()
                        .text_color(p.muted)
                        .truncate()
                        .child(cfg.embedded_hub.room_secret.clone()),
                )
                .child(ui::icon_button(
                    "copy-hub-sec-btn",
                    if hub_sec_copied { "check" } else { "copy" },
                    if hub_sec_copied { p.success } else { p.muted },
                    None,
                    disabled,
                    p,
                    move |_, cx| {
                        let secret = d_hub_copy.read(cx).config.embedded_hub.room_secret.clone();
                        Desktop::flash_copied(&d_hub_copy, "hub_sec", cx);
                        Desktop::execute(&d_hub_copy, Job::CopyText(secret), false, cx);
                    },
                ))
                .child(ui::button_with_icon(
                    "cfg-hub-btn",
                    "sliders",
                    "Configure Hub",
                    ButtonTone::Secondary,
                    disabled,
                    p,
                    move |_, cx| {
                        let pal = Desktop::current_palette(&d_hub_cfg, cx);
                        let cfg = d_hub_cfg.read(cx).config.clone();
                        let form = forms::hub(&cfg, pal, cx);
                        d_hub_cfg.update(cx, |d, _| d.form = Some(form));
                        Desktop::notify_window(&d_hub_cfg, cx);
                    },
                )),
        )
        .when(hub_running, |this| {
            this.child(
                div()
                    .px_3()
                    .py_2()
                    .rounded_xl()
                    .bg(p.success_bg)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(p.success)
                            .child(format!(
                                "{} connected client(s) · :{}",
                                emb.connected_clients, emb.port
                            )),
                    )
                    .child(ui::button_with_icon(
                        "hub-share-qr-btn",
                        "qr-code",
                        "Share Hub QR / URI",
                        ButtonTone::Ghost,
                        disabled,
                        p,
                        move |_, cx| {
                            Desktop::execute(&d_hub_qr, Job::OpenQrModal, false, cx);
                        },
                    )),
            )
        })
        .when_some(emb.error.clone(), |this, err| {
            this.child(
                div()
                    .px_2p5()
                    .py_1p5()
                    .rounded_lg()
                    .bg(p.danger_bg)
                    .text_xs()
                    .text_color(p.danger)
                    .child(err),
            )
        });

    div()
        .id("connections-scroll")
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
                .child(div().flex().gap_4().child(lan_card).child(hub_card))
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
                                    "Connection Profiles (Hub · Direct/VPN · WAN Relay · SSH Tunnel)",
                                    "Run multiple transports concurrently across home, office, Tailscale, or 4G networks.",
                                    p,
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(ui::button_with_icon(
                                            "import-uri-btn",
                                            "link",
                                            "Import URI",
                                            ButtonTone::Secondary,
                                            disabled,
                                            p,
                                            move |_, cx| {
                                                let pal = Desktop::current_palette(&d_import, cx);
                                                let form = forms::import_uri(pal, cx);
                                                d_import.update(cx, |d, _| d.form = Some(form));
                                                Desktop::notify_window(&d_import, cx);
                                            },
                                        ))
                                        .child(ui::button_with_icon(
                                            "new-profile-btn",
                                            "plus",
                                            "Add Connection",
                                            ButtonTone::Primary,
                                            disabled,
                                            p,
                                            move |_, cx| {
                                                d_new.update(cx, |d, _| {
                                                    d.form = Some(forms::choose_profile());
                                                });
                                                Desktop::notify_window(&d_new, cx);
                                            },
                                        )),
                                ),
                        )
                        .child(if cfg.profiles.is_empty() {
                            ui::card(p)
                                .p_6()
                                .border_dashed()
                                .child(ui::empty_state(
                                    "No custom connection profiles yet. Click \"Add Connection\" to add a Hub, Direct VPN peer, WAN Relay room, or SSH tunnel.",
                                    p,
                                ))
                                .into_any_element()
                        } else {
                            div()
                                .flex()
                                .flex_col()
                                .gap_2p5()
                                .children(cfg.profiles.iter().map(|profile| {
                                    let pid = profile.id;
                                    let status = snap
                                        .profile_statuses
                                        .iter()
                                        .find(|s| s.profile_id == pid);
                                    let state = status.map(|s| s.state.as_str()).unwrap_or(
                                        if profile.enabled {
                                            "connecting"
                                        } else {
                                            "disabled"
                                        },
                                    );
                                    let (state_fg, state_bg) = match state {
                                        "connected" => (p.success, p.success_bg),
                                        "connecting" | "reconnecting" => (p.warning, p.warning_bg),
                                        "error" => (p.danger, p.danger_bg),
                                        _ => (p.muted, p.raised),
                                    };
                                    let state_label = match status {
                                        Some(st) if st.attempt > 1 && state == "reconnecting" => {
                                            format!("{} #{}", state.to_uppercase(), st.attempt)
                                        }
                                        _ => state.to_uppercase(),
                                    };
                                    let kind_label = match profile.kind {
                                        ConnectionProfileKind::DirectPeer { .. } => "DIRECT PEER",
                                        ConnectionProfileKind::ExternalHub { .. } => "EXTERNAL HUB",
                                        ConnectionProfileKind::WanRelay { .. } => "WAN RELAY",
                                        ConnectionProfileKind::SshTunnel { .. } => "SSH TUNNEL",
                                    };
                                    let test_res = test_results.get(&pid).cloned();
                                    let is_testing = testing_id == Some(pid);

                                    let profile_for_test = profile.clone();
                                    let profile_for_edit = profile.clone();
                                    let d_test = view.desktop.clone();
                                    let d_edit = view.desktop.clone();
                                    let d_toggle = view.desktop.clone();
                                    let d_del = view.desktop.clone();
                                    let d_pin_test = view.desktop.clone();
                                    let d_pin_err = view.desktop.clone();

                                    ui::card(p)
                                        .p_4()
                                        .flex()
                                        .flex_col()
                                        .gap_2p5()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap_3()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_1()
                                                        .min_w_0()
                                                        .flex_1()
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_wrap()
                                                                .items_center()
                                                                .gap_2()
                                                                .child(
                                                                    div()
                                                                        .text_sm()
                                                                        .font_weight(
                                                                            gpui::FontWeight::BOLD,
                                                                        )
                                                                        .text_color(p.text)
                                                                        .child(profile.name.clone()),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .px_1p5()
                                                                        .py_0p5()
                                                                        .rounded_sm()
                                                                        .bg(p.raised)
                                                                        .text_xs()
                                                                        .font_weight(
                                                                            gpui::FontWeight::SEMIBOLD,
                                                                        )
                                                                        .text_color(p.muted)
                                                                        .child(kind_label),
                                                                )
                                                                .child(ui::pill_badge(
                                                                    state_label,
                                                                    state_fg,
                                                                    state_bg,
                                                                ))
                                                                .when_some(
                                                                    status.and_then(|s| s.rtt_ms),
                                                                    |this, rtt| {
                                                                        let peers = status
                                                                            .map_or(0, |s| s.peer_count);
                                                                        this.child(
                                                                            div()
                                                                                .text_xs()
                                                                                .text_color(p.muted)
                                                                                .child(format!(
                                                                                    "{rtt} ms · {peers} peers"
                                                                                )),
                                                                        )
                                                                    },
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(p.muted)
                                                                .truncate()
                                                                .child(
                                                                    status
                                                                        .map(|s| s.detail.clone())
                                                                        .unwrap_or_else(|| {
                                                                            "Idle".into()
                                                                        }),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1p5()
                                                        .flex_shrink_0()
                                                        .child(ui::button_with_icon(
                                                            ("prof-test", pid.as_u128() as usize),
                                                            "play",
                                                            if is_testing {
                                                                "Testing..."
                                                            } else {
                                                                "Test"
                                                            },
                                                            ButtonTone::Secondary,
                                                            disabled || is_testing,
                                                            p,
                                                            move |_, cx| {
                                                                d_test.update(cx, |d, _| {
                                                                    d.testing_profile_id = Some(pid);
                                                                });
                                                                Desktop::execute(
                                                                    &d_test,
                                                                    Job::TestSavedProfile(
                                                                        pid,
                                                                        profile_for_test.clone(),
                                                                    ),
                                                                    false,
                                                                    cx,
                                                                );
                                                            },
                                                        ))
                                                        .child(ui::icon_button(
                                                            ("prof-edit", pid.as_u128() as usize),
                                                            "pencil",
                                                            p.muted,
                                                            None,
                                                            disabled,
                                                            p,
                                                            move |_, cx| {
                                                                let pal = Desktop::current_palette(
                                                                    &d_edit, cx,
                                                                );
                                                                let form = forms::profile(
                                                                    Some(&profile_for_edit),
                                                                    0,
                                                                    "",
                                                                    pal,
                                                                    cx,
                                                                );
                                                                d_edit.update(cx, |d, _| {
                                                                    d.form = Some(form)
                                                                });
                                                                Desktop::notify_window(&d_edit, cx);
                                                            },
                                                        ))
                                                        .child(ui::toggle_pill(
                                                            ("prof-tog", pid.as_u128() as usize),
                                                            if profile.enabled { "On" } else { "Off" },
                                                            profile.enabled,
                                                            disabled,
                                                            p,
                                                            move |_, cx| {
                                                                Desktop::execute(
                                                                    &d_toggle,
                                                                    Job::ToggleProfile(pid),
                                                                    false,
                                                                    cx,
                                                                );
                                                            },
                                                        ))
                                                        .child(ui::icon_button(
                                                            ("prof-del", pid.as_u128() as usize),
                                                            "trash",
                                                            p.subtle,
                                                            None,
                                                            disabled,
                                                            p,
                                                            move |_, cx| {
                                                                d_del.update(cx, |d, _| {
                                                                    d.confirmation = Some(
                                                                        Job::DeleteProfile(pid),
                                                                    );
                                                                    d.form = Some(forms::confirm(
                                                                        FormKind::Confirm,
                                                                        "Delete connection?",
                                                                        "This removes the saved connection profile.",
                                                                        "Delete",
                                                                    ));
                                                                });
                                                                Desktop::notify_window(&d_del, cx);
                                                            },
                                                        )),
                                                ),
                                        )
                                        .when_some(test_res.clone(), |this, res| {
                                            let fp = res.detected_cert_fingerprint.clone();
                                            let (fg, bg) = if res.ok {
                                                (p.success, p.success_bg)
                                            } else {
                                                (p.danger, p.danger_bg)
                                            };
                                            let msg = match res.rtt_ms {
                                                Some(ms) => format!("{} ({ms} ms)", res.message),
                                                None => res.message,
                                            };
                                            this.child(
                                                div()
                                                    .px_3()
                                                    .py_1p5()
                                                    .rounded_lg()
                                                    .bg(bg)
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap_2()
                                                    .child(div().text_xs().text_color(fg).child(msg))
                                                    .when_some(fp, |el, fp| {
                                                        el.child(ui::button_with_icon(
                                                            ("pin-test", pid.as_u128() as usize),
                                                            "shield-check",
                                                            "Trust & Pin Cert",
                                                            ButtonTone::Primary,
                                                            disabled,
                                                            p,
                                                            move |_, cx| {
                                                                Desktop::execute(
                                                                    &d_pin_test,
                                                                    Job::PinProfileCert(
                                                                        pid,
                                                                        fp.clone(),
                                                                    ),
                                                                    false,
                                                                    cx,
                                                                );
                                                            },
                                                        ))
                                                    }),
                                            )
                                        })
                                        .when(test_res.is_none(), |this| {
                                            let err = status.and_then(|s| s.last_error.clone());
                                            let fp = status.and_then(|s| {
                                                s.detected_cert_fingerprint.clone()
                                            });
                                            this.when_some(err, |el, err| {
                                                el.child(
                                                    div()
                                                        .px_3()
                                                        .py_1p5()
                                                        .rounded_lg()
                                                        .bg(p.warning_bg)
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap_2()
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1p5()
                                                                .min_w_0()
                                                                .child(icons::icon(
                                                                    "alert-triangle",
                                                                    14.0,
                                                                    p.warning,
                                                                ))
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(p.warning)
                                                                        .child(err),
                                                                ),
                                                        )
                                                        .when_some(fp, |btn_el, fp| {
                                                            btn_el.child(ui::button_with_icon(
                                                                ("pin-err", pid.as_u128() as usize),
                                                                "shield-check",
                                                                "Trust Self-Signed Cert",
                                                                ButtonTone::Primary,
                                                                disabled,
                                                                p,
                                                                move |_, cx| {
                                                                    Desktop::execute(
                                                                        &d_pin_err,
                                                                        Job::PinProfileCert(
                                                                            pid,
                                                                            fp.clone(),
                                                                        ),
                                                                        false,
                                                                        cx,
                                                                    );
                                                                },
                                                            ))
                                                        }),
                                                )
                                            })
                                        })
                                }))
                                .into_any_element()
                        }),
                ),
        )
        .into_any_element()
}
