use clipnet_core::{
    config::{
        AppConfig, ConnectionProfile, ConnectionProfileKind, EmbeddedHubConfig, LanDiscoveryConfig,
        SyncDirection,
    },
    engine::SyncEngine,
    transport::{p2p_server::PairResponseAction, ConnectionTestResult, OutboundPairInfo},
};
use std::{collections::HashMap, path::PathBuf};
use uuid::Uuid;

#[derive(Clone)]
pub enum Job {
    Copy(Uuid),
    Resend(Uuid),
    Pin(Uuid),
    Delete(Uuid),
    Clear(bool),
    HistoryFolder(Uuid),
    SendFiles(Vec<PathBuf>),
    PickFiles,
    Browse { field: String },
    Approve(Uuid),
    RejectTransfer(Uuid),
    CancelTransfer(Uuid),
    DismissTransfer(Uuid),
    ClearFinishedTransfers,
    TransferFolder(Uuid),
    Direction(SyncDirection),
    Pair(String),
    VerifyPin(Uuid, String),
    CancelPair(Uuid),
    PairResponse(Uuid, PairResponseAction),
    PeerSettings(Uuid, bool, Option<SyncDirection>),
    Reconnect(Uuid),
    Revoke(Uuid),
    Ping,
    Lan(LanDiscoveryConfig),
    Hub(EmbeddedHubConfig),
    SaveProfile(ConnectionProfile),
    TestProfile(ConnectionProfile),
    TestSavedProfile(Uuid, ConnectionProfile),
    PinProfileCert(Uuid, String),
    DeleteProfile(Uuid),
    ToggleProfile(Uuid),
    QuickToggleLan(bool),
    QuickToggleHub(bool),
    QuickUpdateConfig(Box<AppConfig>),
    Import(String),
    OpenQrModal,
    CopyText(String),
    Settings(usize, Box<AppConfig>),
    Reset,
    Diagnostics,
}

pub enum Outcome {
    Message(String),
    EditField(String, String),
    Pair(OutboundPairInfo),
    ConnectionTest(ConnectionTestResult),
    ProfileTest(Uuid, ConnectionTestResult),
    QrModal(String),
}

pub async fn run(engine: &SyncEngine, job: Job) -> Result<Outcome, String> {
    let message = match job {
        Job::Copy(id) => {
            engine.copy_history_item(id).await?;
            "Copied to clipboard"
        }
        Job::Resend(id) => {
            engine.resend_history_item(id, None).await?;
            "Item sent to connected peers"
        }
        Job::Pin(id) => {
            engine.toggle_pin_history(id).await?;
            "Pin updated"
        }
        Job::Delete(id) => {
            engine.delete_history_item(id).await?;
            "Item deleted"
        }
        Job::Clear(peers) => {
            engine.clear_unpinned_history(peers).await;
            "Unpinned history cleared"
        }
        Job::HistoryFolder(id) => {
            let entries = engine.get_history().await;
            let path = entries
                .iter()
                .find(|item| item.id == id)
                .and_then(|item| item.file_paths.first())
                .ok_or("File path unavailable")?;
            show_folder(path)?;
            "Opened folder"
        }
        Job::PickFiles => {
            let Some(files) = rfd::AsyncFileDialog::new().pick_files().await else {
                return Ok(Outcome::Message(String::new()));
            };
            engine
                .send_files(
                    files.iter().map(|file| file.path().to_owned()).collect(),
                    None,
                )
                .await?;
            "File offer sent"
        }
        Job::SendFiles(paths) => {
            engine.send_files(paths, None).await?;
            "File offer sent"
        }
        Job::Browse { field } => {
            let dialog = rfd::AsyncFileDialog::new();
            let selected = if field == "download" {
                dialog.pick_folder().await
            } else {
                dialog.pick_file().await
            };
            return Ok(match selected {
                Some(path) => Outcome::EditField(field, path.path().to_string_lossy().into_owned()),
                None => Outcome::Message(String::new()),
            });
        }
        Job::Approve(id) => {
            engine.approve_transfer(id).await?;
            "Transfer approved"
        }
        Job::RejectTransfer(id) => {
            engine.reject_transfer(id).await?;
            "Transfer rejected"
        }
        Job::CancelTransfer(id) => {
            engine.cancel_transfer(id).await?;
            "Transfer cancelled"
        }
        Job::DismissTransfer(id) => {
            if engine.dismiss_transfer(id).await? {
                "Transfer cleared"
            } else {
                ""
            }
        }
        Job::ClearFinishedTransfers => {
            let count = engine.clear_finished_transfers().await;
            return Ok(Outcome::Message(match count {
                0 => "No finished transfers to clear".into(),
                1 => "Cleared 1 finished transfer".into(),
                n => format!("Cleared {n} finished transfers"),
            }));
        }
        Job::TransferFolder(id) => {
            let transfers = engine.list_transfers().await;
            let path = transfers
                .iter()
                .find(|transfer| transfer.transfer_id == id)
                .and_then(|transfer| transfer.dest_paths.first())
                .ok_or("Transfer has no local file")?;
            show_folder(path)?;
            "Opened received folder"
        }
        Job::Direction(direction) => {
            engine.set_sync_direction(direction).await?;
            "Sync direction updated"
        }
        Job::Pair(address) => return engine.start_pairing(&address).await.map(Outcome::Pair),
        Job::VerifyPin(id, pin) => {
            engine.submit_pair_pin(id, &pin).await?;
            "Device paired"
        }
        Job::CancelPair(id) => {
            engine.cancel_pairing(id).await?;
            "Pairing cancelled"
        }
        Job::PairResponse(id, response) => {
            engine.respond_incoming_pair(id, response).await?;
            if response == PairResponseAction::RequirePin {
                "PIN issued"
            } else {
                "Request rejected"
            }
        }
        Job::PeerSettings(id, muted, direction) => {
            engine.update_peer_settings(id, muted, direction).await?;
            "Device settings saved"
        }
        Job::Reconnect(id) => {
            engine.reconnect_lan_peer(id).await?;
            "Reconnection requested"
        }
        Job::Revoke(id) => {
            engine.revoke_peer(id).await?;
            "Device trust removed"
        }
        Job::Ping => {
            engine.ping_peers().await;
            "Ping sent"
        }
        Job::Lan(config) => {
            engine.update_lan_config(config).await?;
            "LAN settings saved"
        }
        Job::Hub(config) => {
            engine.update_embedded_hub(config).await?;
            "Hub settings saved"
        }
        Job::SaveProfile(profile) => {
            engine.save_profile(profile).await?;
            "Connection saved"
        }
        Job::TestProfile(profile) => {
            return Ok(Outcome::ConnectionTest(engine.test_profile(profile).await));
        }
        Job::TestSavedProfile(id, profile) => {
            return Ok(Outcome::ProfileTest(id, engine.test_profile(profile).await));
        }
        Job::PinProfileCert(id, fp) => {
            let config = engine.get_config().await;
            let mut profile = config
                .profiles
                .iter()
                .find(|profile| profile.id == id)
                .cloned()
                .ok_or("Connection no longer exists")?;
            match &mut profile.kind {
                ConnectionProfileKind::DirectPeer {
                    cert_fingerprint, ..
                }
                | ConnectionProfileKind::ExternalHub {
                    cert_fingerprint, ..
                } => {
                    *cert_fingerprint = Some(fp);
                }
                _ => return Err("Profile does not use TLS certificate pinning".into()),
            }
            engine.save_profile(profile).await?;
            "TLS certificate pinned"
        }
        Job::DeleteProfile(id) => {
            engine.delete_profile(id).await?;
            "Connection deleted"
        }
        Job::ToggleProfile(id) => {
            let config = engine.get_config().await;
            let profile = config
                .profiles
                .iter()
                .find(|profile| profile.id == id)
                .ok_or("Connection no longer exists")?;
            engine.toggle_profile(id, !profile.enabled).await?;
            "Connection updated"
        }
        Job::QuickToggleLan(enabled) => {
            let mut lan = engine.get_config().await.lan;
            lan.enabled = enabled;
            engine.update_lan_config(lan).await?;
            if enabled {
                "LAN discovery enabled"
            } else {
                "LAN discovery disabled"
            }
        }
        Job::QuickToggleHub(enabled) => {
            let mut hub = engine.get_config().await.embedded_hub;
            hub.enabled = enabled;
            engine.update_embedded_hub(hub).await?;
            if enabled {
                "Embedded hub started"
            } else {
                "Embedded hub stopped"
            }
        }
        Job::QuickUpdateConfig(update) => {
            let current = engine.get_config().await;
            let previous_autostart = current.ui.autostart;
            let new_autostart = update.ui.autostart;
            if new_autostart != previous_autostart {
                crate::platform::set_autostart(new_autostart)?;
            }
            if let Err(error) = engine.update_config(*update).await {
                if new_autostart != previous_autostart {
                    let _ = crate::platform::set_autostart(previous_autostart);
                }
                return Err(error);
            }
            "Settings saved"
        }
        Job::Import(uri) => {
            let profile = invite_profile(&uri)?;
            let message = format!("Added and enabled {}", profile.name);
            engine.save_profile(profile).await?;
            return Ok(Outcome::Message(message));
        }
        Job::OpenQrModal => return Ok(Outcome::QrModal(engine.build_qr_share_uri().await)),
        Job::CopyText(value) => {
            engine.copy_text_to_clipboard(value).await?;
            "Copied to clipboard"
        }
        Job::Settings(section, update) => {
            let mut config = engine.get_config().await;
            let previous_autostart = config.ui.autostart;
            match section {
                0 => {
                    config.ui.theme = update.ui.theme;
                    config.ui.minimize_to_tray = update.ui.minimize_to_tray;
                    config.ui.start_minimized = update.ui.start_minimized;
                    config.ui.notifications_enabled = update.ui.notifications_enabled;
                    config.ui.autostart = update.ui.autostart;
                }
                1 => {
                    config.formats = update.formats;
                    config.ui.history_limit = update.ui.history_limit;
                    config.ui.download_dir = update.ui.download_dir;
                }
                2 => config.privacy = update.privacy,
                _ => config.identity.device_name = update.identity.device_name,
            }
            if config.ui.autostart != previous_autostart {
                crate::platform::set_autostart(config.ui.autostart)?;
            }
            if let Err(error) = engine.update_config(config).await {
                if section == 0 {
                    let _ = crate::platform::set_autostart(previous_autostart);
                }
                return Err(error);
            }
            "Settings saved"
        }
        Job::Reset => {
            engine.regenerate_identity().await?;
            "Device identity reset"
        }
        Job::Diagnostics => {
            let value = serde_json::to_string_pretty(&engine.snapshot().await)
                .map_err(|error| error.to_string())?;
            engine.copy_text_to_clipboard(value).await?;
            "Diagnostics copied"
        }
    };
    Ok(Outcome::Message(message.into()))
}

fn show_folder(path: &str) -> Result<(), String> {
    let path = std::path::Path::new(path);
    let folder = if path.is_dir() {
        path
    } else {
        path.parent().ok_or("Folder unavailable")?
    };
    open::that_detached(folder).map_err(|error| error.to_string())
}

pub fn invite_profile(uri: &str) -> Result<ConnectionProfile, String> {
    let (kind, query) = uri
        .trim()
        .strip_prefix("clipnet://")
        .and_then(|value| value.split_once('?'))
        .ok_or("Expected a ClipboardNet hub or relay invite")?;
    let fields: HashMap<_, _> = query
        .split('&')
        .filter_map(|field| field.split_once('='))
        .map(|(key, value)| {
            Ok((
                urlencoding::decode(key)?.into_owned(),
                urlencoding::decode(value)?.into_owned(),
            ))
        })
        .collect::<Result<_, std::string::FromUtf8Error>>()
        .map_err(|_| "Invalid invite")?;
    let required = |key: &str| {
        fields
            .get(key)
            .filter(|value| !value.trim().is_empty())
            .cloned()
            .ok_or_else(|| format!("Missing {key} in invite"))
    };
    let name = fields.get("name").filter(|name| !name.trim().is_empty());
    let (name, kind) = match kind {
        "hub" => (
            name.map_or_else(|| "Imported Hub".into(), |name| format!("{name} Hub")),
            ConnectionProfileKind::ExternalHub {
                url: required("url")?,
                room_secret: required("secret")?,
                cert_fingerprint: fields
                    .get("fp")
                    .filter(|fingerprint| !fingerprint.is_empty())
                    .cloned(),
            },
        ),
        "relay" => (
            name.cloned().unwrap_or_else(|| "WAN Relay Room".into()),
            ConnectionProfileKind::WanRelay {
                relay_url: required("url")?,
                room_code: required("room")?,
            },
        ),
        _ => return Err("Expected a ClipboardNet hub or relay invite".into()),
    };
    Ok(ConnectionProfile {
        id: Uuid::new_v4(),
        enabled: true,
        name,
        kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_existing_hub_and_relay_invites() {
        let hub = invite_profile(
            "clipnet://hub?url=wss%3A%2F%2Fhub.example&secret=demo&fp=AA%3ABB&name=Office",
        )
        .unwrap();
        assert_eq!(hub.name, "Office Hub");
        assert!(matches!(
            hub.kind,
            ConnectionProfileKind::ExternalHub {
                url,
                room_secret,
                cert_fingerprint
            }
            if url == "wss://hub.example"
                && room_secret == "demo"
                && cert_fingerprint.as_deref() == Some("AA:BB")
        ));
        let relay =
            invite_profile("clipnet://relay?url=wss%3A%2F%2Frelay.example&room=DEMO").unwrap();
        assert!(matches!(
            relay.kind,
            ConnectionProfileKind::WanRelay { room_code, .. } if room_code == "DEMO"
        ));
        assert!(invite_profile("clipnet://hub?url=wss%3A%2F%2Fhub.example").is_err());
    }
}
