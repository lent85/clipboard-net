use crate::{HistoryWindow, StatusRow};
use clipnet_core::{
    config::{AppConfig, SyncDirection, ThemeMode},
    engine::TelemetrySnapshot,
    transfer::{TransferDirection, TransferInfo, TransferState},
    transport::{
        p2p_server::{IncomingPairStatus, IncomingPairUi},
        OutboundPairInfo, OutboundPairState,
    },
};
use slint::{ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::rc::Rc;
use uuid::Uuid;

pub fn theme(ui: &HistoryWindow, mode: ThemeMode) {
    ui.invoke_apply_theme(match mode {
        ThemeMode::Dark => 0,
        ThemeMode::Light => 1,
        ThemeMode::System => 2,
    });
}

pub fn select(current: &str, ids: impl Iterator<Item = Uuid>) -> String {
    let mut ids = ids.peekable();
    let fallback = ids.peek().map(Uuid::to_string).unwrap_or_default();
    if Uuid::parse_str(current).is_ok_and(|current| ids.any(|id| id == current)) {
        current.to_owned()
    } else {
        fallback
    }
}

pub fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    Rc::new(VecModel::from(rows)).into()
}

pub fn header(ui: &HistoryWindow, snap: &TelemetrySnapshot, demo: bool) {
    ui.set_machine(format!("{}\n{}", snap.device_name, snap.os).into());
    ui.set_local_name(format!("{} · {}", snap.device_name, snap.fingerprint).into());
    let rtt = snap
        .avg_rtt_ms
        .map_or("—".into(), |time| format!("{time} ms"));
    ui.set_status(if demo {
        "Demo · 100 items".into()
    } else {
        format!(
            "{:?}   ·   {} online   ·   RTT {rtt}   ·   ↑ {}   ↓ {}",
            snap.overall_status,
            snap.connected_peers_count,
            bytes(snap.tx_bytes),
            bytes(snap.rx_bytes)
        )
        .into()
    });
    ui.set_direction(match snap.sync_direction {
        SyncDirection::Bidirectional => 0,
        SyncDirection::SendOnly => 1,
        SyncDirection::ReceiveOnly => 2,
        SyncDirection::Paused => 3,
    });
}

pub fn diagnostics(ui: &HistoryWindow, snap: &TelemetrySnapshot) {
    let clipboard = &snap.clipboard_health;
    ui.set_diagnostics(
        format!(
            "{} · {} · {}",
            clipboard.backend_name, clipboard.session_type, clipboard.detail
        )
        .into(),
    );
    ui.set_logs(model(
        snap.recent_logs
            .iter()
            .take(40)
            .map(|entry| format!("{} · {}", entry.level, entry.message).into())
            .collect(),
    ));
}

pub fn devices(ui: &HistoryWindow, snap: &TelemetrySnapshot) {
    let mut rows = Vec::new();
    for peer in &snap.trusted_peers {
        let live = snap
            .active_peers
            .iter()
            .find(|live| live.device_id == peer.device_id);
        let status = match live {
            Some(live) => format!(
                "{}{}",
                live.channel_label,
                live.rtt_ms
                    .map_or(String::new(), |ms| format!(" · {ms} ms"))
            ),
            None => "Offline".into(),
        };
        rows.push(row(
            peer.device_id,
            &peer.device_name,
            format!(
                "{} · {} · {}",
                peer.os,
                peer.last_addr.as_deref().unwrap_or("No address"),
                peer.fingerprint
            ),
            if peer.muted {
                format!("{status} · Muted")
            } else {
                status
            },
        ));
    }
    for peer in &snap.discovered_peers {
        if !snap
            .trusted_peers
            .iter()
            .any(|trusted| trusted.device_id == peer.device_id)
        {
            rows.push(row(
                peer.device_id,
                &peer.device_name,
                format!(
                    "{} · {} · {}",
                    peer.os,
                    peer.addrs.join(", "),
                    peer.fingerprint
                ),
                "Discovered".into(),
            ));
        }
    }
    for peer in &snap.active_peers {
        if !rows
            .iter()
            .any(|row| row.id.as_str() == peer.device_id.to_string())
        {
            rows.push(row(
                peer.device_id,
                &peer.device_name,
                format!("{} · {}", peer.os, peer.fingerprint),
                peer.channel_label.clone(),
            ));
        }
    }
    let id = select(
        ui.get_device_id().as_str(),
        rows.iter().filter_map(|row| Uuid::parse_str(&row.id).ok()),
    );
    ui.set_device_id(id.as_str().into());
    ui.set_devices(model(rows));
    select_device(ui, snap, &id);
}

pub fn select_device(ui: &HistoryWindow, snap: &TelemetrySnapshot, id: &str) {
    let Ok(id) = Uuid::parse_str(id) else {
        ui.set_device_kind("".into());
        return;
    };
    let kind = if snap.trusted_peers.iter().any(|peer| peer.device_id == id) {
        "trusted"
    } else if snap
        .discovered_peers
        .iter()
        .any(|peer| peer.device_id == id)
    {
        "discovered"
    } else {
        ""
    };
    ui.set_device_kind(kind.into());
}

pub fn network(ui: &HistoryWindow, snap: &TelemetrySnapshot, config: &AppConfig, ips: &str) {
    ui.set_network(format!("LAN discovery: {}\n{}", snap.discovery_status.detail, ips).into());
    let hub = &snap.embedded_hub;
    ui.set_hub_running(hub.running);
    ui.set_hub(if hub.running {
        format!(
            "Embedded hub · {}:{} · {} clients{}",
            hub.bind_addr,
            hub.port,
            hub.connected_clients,
            hub.tls_fingerprint
                .as_ref()
                .map_or(String::new(), |fp| format!(" · TLS {fp}"))
        )
        .into()
    } else {
        format!(
            "Embedded hub · {}",
            hub.error.as_deref().unwrap_or("Stopped")
        )
        .into()
    });
    let id = select(
        ui.get_profile_id().as_str(),
        config.profiles.iter().map(|profile| profile.id),
    );
    ui.set_profile_id(id.as_str().into());
    ui.set_profiles(model(
        config
            .profiles
            .iter()
            .map(|profile| {
                let status = snap
                    .profile_statuses
                    .iter()
                    .find(|status| status.profile_id == profile.id);
                row(
                    profile.id,
                    &profile.name,
                    status.map_or(String::new(), |s| {
                        format!(
                            "{} · {}",
                            s.kind_label,
                            s.last_error.as_deref().unwrap_or(&s.detail)
                        )
                    }),
                    if profile.enabled {
                        status.map_or("Enabled".into(), |s| s.state.clone())
                    } else {
                        "Disabled".into()
                    },
                )
            })
            .collect(),
    ));
    select_profile(ui, config, &id);
}

pub fn select_profile(ui: &HistoryWindow, config: &AppConfig, id: &str) {
    let profile = Uuid::parse_str(id)
        .ok()
        .and_then(|id| config.profiles.iter().find(|profile| profile.id == id));
    ui.set_profile_state(if profile.is_some_and(|profile| profile.enabled) {
        "enabled".into()
    } else {
        "disabled".into()
    });
}

pub fn transfers(ui: &HistoryWindow, items: &[TransferInfo]) {
    let current = select(
        ui.get_transfer_id().as_str(),
        items.iter().map(|transfer| transfer.transfer_id),
    );
    ui.set_transfer_id(current.as_str().into());
    ui.set_transfers(model(items.iter().map(transfer_row).collect()));
    select_transfer(ui, items, &current);
}

pub fn select_transfer(ui: &HistoryWindow, items: &[TransferInfo], id: &str) {
    ui.set_active_transfer(
        Uuid::parse_str(id)
            .ok()
            .and_then(|id| items.iter().find(|item| item.transfer_id == id))
            .map(transfer_row)
            .unwrap_or_default(),
    );
}

fn transfer_row(item: &TransferInfo) -> StatusRow {
    let state = match (item.state, item.direction) {
        (TransferState::PendingApproval, TransferDirection::Incoming) => "Pending approval",
        (TransferState::PendingApproval, _) => "Waiting for peer",
        (TransferState::Transferring, TransferDirection::Incoming) => "Receiving",
        (TransferState::Transferring, _) => "Sending",
        (TransferState::Completed, _) => "Completed",
        (TransferState::Failed, _) => "Failed",
        (TransferState::Cancelled, _) => "Cancelled",
        (TransferState::Rejected, _) => "Rejected",
    };
    let detail = item.error.clone().unwrap_or_else(|| {
        format!(
            "{} / {} · {}/s{} · {}",
            bytes(item.bytes_transferred),
            bytes(item.total_bytes),
            bytes(item.speed_bps),
            item.eta_secs
                .map_or(String::new(), |seconds| format!(" · ETA {seconds}s")),
            item.file_names
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        )
    });
    StatusRow {
        has_folder: !item.dest_paths.is_empty() && item.state == TransferState::Completed,
        progress: if item.total_bytes == 0 {
            0.0
        } else {
            (item.bytes_transferred as f32 / item.total_bytes as f32).min(1.0)
        },
        ..row(
            item.transfer_id,
            &format!("{} · {} files", item.peer_name, item.file_count),
            detail,
            state.into(),
        )
    }
}

pub fn incoming(ui: &HistoryWindow, items: &[IncomingPairUi]) {
    let current = select(
        ui.get_pair_id().as_str(),
        items.iter().map(|pair| pair.request_id),
    );
    ui.set_pair_id(current.as_str().into());
    ui.set_pairs(model(
        items
            .iter()
            .map(|pair| {
                row(
                    pair.request_id,
                    &pair.device_name,
                    format!("{} · {}", pair.os, pair.remote_addr),
                    pair_state(pair).into(),
                )
            })
            .collect(),
    ));
    select_pair(ui, items, &current);
}

pub fn select_pair(ui: &HistoryWindow, items: &[IncomingPairUi], id: &str) {
    let item = Uuid::parse_str(id)
        .ok()
        .and_then(|id| items.iter().find(|item| item.request_id == id));
    ui.set_pair_state(item.map_or("", pair_state).into());
    ui.set_pair_detail(
        item.map_or(String::new(), |item| {
            let remaining = (item.expires_at_ms - now_ms()).max(0) / 1000;
            format!(
                "{} · {} · {}s remaining{}",
                item.device_name,
                item.fingerprint,
                remaining,
                if item.status == IncomingPairStatus::PinIssued {
                    format!(" · PIN {}", item.pin)
                } else {
                    String::new()
                }
            )
        })
        .into(),
    );
}

fn pair_state(pair: &IncomingPairUi) -> &'static str {
    match pair.status {
        IncomingPairStatus::Pending => "Awaiting approval",
        IncomingPairStatus::PinIssued => "PIN issued",
    }
}

pub fn outbound(ui: &HistoryWindow, pair: &OutboundPairInfo) {
    let active = matches!(
        pair.state,
        OutboundPairState::WaitingApproval
            | OutboundPairState::PinRequired
            | OutboundPairState::Verifying
    );
    ui.set_outbound_id(if active {
        pair.session_id.to_string().into()
    } else {
        "".into()
    });
    ui.set_outbound_pin(pair.state == OutboundPairState::PinRequired);
    let time = (pair.expires_at_ms - now_ms()).max(0) / 1000;
    ui.set_outbound_message(
        format!(
            "{} · {:?}{}{}\n{}",
            pair.target_name,
            pair.state,
            if active {
                format!(" · {time}s remaining")
            } else {
                String::new()
            },
            pair.message
                .as_ref()
                .map_or(String::new(), |message| format!(" · {message}")),
            pair.target_fingerprint
        )
        .into(),
    );
}

fn row(id: Uuid, title: &str, detail: String, state: String) -> StatusRow {
    StatusRow {
        id: id.to_string().into(),
        title: title.into(),
        detail: detail.into(),
        state: state.into(),
        progress: 0.0,
        has_folder: false,
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn bytes(value: u64) -> String {
    if value < 1024 {
        return format!("{value} B");
    }
    let exponent = ((value.ilog2() / 10) as usize).min(4);
    format!(
        "{:.1} {}",
        value as f64 / 1024f64.powi(exponent as i32),
        ["B", "KiB", "MiB", "GiB", "TiB"][exponent]
    )
}

pub fn qr(uri: &str) -> Result<slint::Image, String> {
    let code = qrcode::QrCode::new(uri.as_bytes()).map_err(|error| error.to_string())?;
    let width = code.width();
    let size = (width + 8) * 4;
    let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(size as u32, size as u32);
    for (index, pixel) in pixels.make_mut_slice().iter_mut().enumerate() {
        let x = index % size / 4;
        let y = index / size / 4;
        let dark = (4..width + 4).contains(&x)
            && (4..width + 4).contains(&y)
            && code[(x - 4, y - 4)] == qrcode::Color::Dark;
        let shade = if dark { 0 } else { 255 };
        *pixel = Rgba8Pixel {
            r: shade,
            g: shade,
            b: shade,
            a: 255,
        };
    }
    Ok(slint::Image::from_rgba8(pixels))
}
