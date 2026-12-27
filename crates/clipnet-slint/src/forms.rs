use crate::{FormField, HistoryWindow};
use clipnet_core::config::{
    AppConfig, ConnectionProfile, ConnectionProfileKind, EmbeddedHubConfig, LanDiscoveryConfig,
    SyncDirection, ThemeMode,
};
use slint::{Model, SharedString, VecModel};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use uuid::Uuid;

pub const PROFILE_TYPES: [&str; 4] = [
    "Direct / VPN mesh",
    "External hub",
    "WAN relay",
    "SSH tunnel",
];
pub const DIRECTIONS: [&str; 5] = [
    "Use app setting",
    "Bidirectional",
    "Send only",
    "Receive only",
    "Paused",
];

#[derive(Clone, Copy)]
pub enum FormKind {
    Settings(usize),
    Lan,
    Hub,
    ChooseProfile,
    Profile {
        mode: usize,
        id: Uuid,
        enabled: bool,
    },
    Peer(Uuid),
    Import,
    Share,
    LocalIp,
    Confirm,
}

pub struct Form {
    pub kind: FormKind,
    fields: Rc<VecModel<FormField>>,
    values: RefCell<HashMap<String, String>>,
    pub detected_fingerprint: Option<String>,
}

impl Form {
    pub fn open(
        ui: &HistoryWindow,
        kind: FormKind,
        title: &str,
        submit: &str,
        fields: Vec<FormField>,
    ) -> Self {
        let fields = Rc::new(VecModel::from(fields));
        ui.set_dialog_title(title.into());
        ui.set_dialog_submit(submit.into());
        ui.set_dialog_note("".into());
        ui.set_dialog_image(slint::Image::default());
        ui.set_can_test(matches!(kind, FormKind::Profile { .. }));
        ui.set_can_pin(false);
        ui.set_dialog_aux(
            match kind {
                FormKind::Hub => "Copy secret",
                FormKind::Profile { mode: 2, .. } => "New room code",
                _ => "",
            }
            .into(),
        );
        ui.set_fields(fields.clone().into());
        Self {
            kind,
            fields,
            values: RefCell::new(HashMap::new()),
            detected_fingerprint: None,
        }
    }

    pub fn close(ui: &HistoryWindow) {
        ui.set_dialog_title("".into());
        ui.set_fields(Default::default());
        ui.set_dialog_image(slint::Image::default());
    }

    pub fn edit(&self, key: &str, value: &str, refresh: bool) {
        self.values
            .borrow_mut()
            .insert(key.to_owned(), value.to_owned());
        if !refresh {
            return;
        }
        for (index, mut field) in self.fields.iter().enumerate() {
            if field.key.as_str() == key && field.value.as_str() != value {
                field.value = value.into();
                self.fields.set_row_data(index, field);
                break;
            }
        }
    }

    pub fn value(&self, key: &str) -> String {
        if let Some(value) = self.values.borrow().get(key) {
            return value.clone();
        }
        self.fields
            .iter()
            .find(|field| field.key.as_str() == key)
            .map(|field| field.value.to_string())
            .unwrap_or_default()
    }

    fn flag(&self, key: &str) -> bool {
        self.value(key) == "true"
    }

    fn optional(&self, key: &str) -> Option<String> {
        let value = self.value(key).trim().to_owned();
        (!value.is_empty()).then_some(value)
    }

    fn required(&self, key: &str, label: &str) -> Result<String, String> {
        self.optional(key)
            .ok_or_else(|| format!("{label} is required"))
    }

    fn number<T: std::str::FromStr + PartialEq + Default>(
        &self,
        key: &str,
        label: &str,
    ) -> Result<T, String> {
        let number = self
            .value(key)
            .trim()
            .parse::<T>()
            .map_err(|_| format!("Enter a valid {label}"))?;
        if number == T::default() {
            return Err(format!("{label} must be greater than zero"));
        }
        Ok(number)
    }

    pub fn profile(&self) -> Result<ConnectionProfile, String> {
        let FormKind::Profile { mode, id, enabled } = self.kind else {
            return Err("No connection is being edited".into());
        };
        Ok(ConnectionProfile {
            id,
            name: self.required("name", "Connection name")?,
            enabled,
            kind: match mode {
                0 => ConnectionProfileKind::DirectPeer {
                    host: self.required("host", "Host")?,
                    port: self.number("port", "port")?,
                    use_tls: self.flag("tls"),
                    cert_fingerprint: self.optional("fingerprint"),
                    shared_secret: self.required("secret", "Shared secret")?,
                },
                1 => ConnectionProfileKind::ExternalHub {
                    url: self.required("host", "WebSocket URL")?,
                    cert_fingerprint: self.optional("fingerprint"),
                    room_secret: self.required("secret", "Room secret")?,
                },
                2 => ConnectionProfileKind::WanRelay {
                    relay_url: self.required("host", "Relay URL")?,
                    room_code: self.required("secret", "Room code")?,
                },
                _ => ConnectionProfileKind::SshTunnel {
                    ssh_host: self.required("host", "SSH host")?,
                    ssh_port: self.number("port", "SSH port")?,
                    ssh_user: self.optional("user"),
                    identity_file: self.optional("key"),
                    remote_host: self.required("remote", "Remote host")?,
                    remote_port: self.number("remote-port", "remote port")?,
                    room_secret: self.required("secret", "Room secret")?,
                },
            },
        })
    }

    pub fn lan(&self) -> Result<LanDiscoveryConfig, String> {
        Ok(LanDiscoveryConfig {
            enabled: self.flag("enabled"),
            listen_port: self.number("listen", "TCP port")?,
            udp_beacon_port: self.number("udp", "UDP port")?,
            broadcast_interface: self.optional("interface"),
            ignore_docker_interfaces: self.flag("docker"),
            ignored_ipv4_cidrs: self
                .value("cidrs")
                .split(|ch: char| ch == ',' || ch.is_whitespace())
                .filter(|part| !part.is_empty())
                .map(|part| {
                    part.parse()
                        .map_err(|_| format!("Invalid IPv4 CIDR: {part}"))
                })
                .collect::<Result<_, _>>()?,
        })
    }

    pub fn hub(&self) -> Result<EmbeddedHubConfig, String> {
        Ok(EmbeddedHubConfig {
            enabled: self.flag("enabled"),
            bind_addr: self.required("host", "Bind address")?,
            port: self.number("port", "hub port")?,
            use_tls: self.flag("tls"),
            room_secret: self.required("secret", "Room secret")?,
        })
    }

    pub fn update_settings(
        &self,
        mut config: AppConfig,
        section: usize,
    ) -> Result<AppConfig, String> {
        match section {
            0 => {
                config.ui.theme = match self.value("theme").as_str() {
                    "Light" => ThemeMode::Light,
                    "System" => ThemeMode::System,
                    _ => ThemeMode::Dark,
                };
                config.ui.minimize_to_tray = self.flag("tray");
                config.ui.start_minimized = self.flag("minimized");
                config.ui.notifications_enabled = self.flag("notifications");
                config.ui.autostart = self.flag("autostart");
            }
            1 => {
                config.formats.text = self.flag("text");
                config.formats.html = self.flag("html");
                config.formats.image = self.flag("image");
                config.formats.files = self.flag("files");
                config.formats.max_auto_sync_mb = self.number("sync-limit", "auto-sync limit")?;
                config.formats.max_inline_image_mb =
                    self.number("image-limit", "inline image limit")?;
                config.ui.history_limit = self.number("history-limit", "history limit")?;
                config.ui.download_dir = self.required("download", "Download folder")?;
            }
            2 => {
                config.privacy.skip_password_managers = self.flag("passwords");
                config.privacy.blocked_patterns = self
                    .value("patterns")
                    .lines()
                    .map(str::trim)
                    .filter(|pattern| !pattern.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            _ => config.identity.device_name = self.required("device-name", "Device name")?,
        }
        Ok(config)
    }

    pub fn peer_settings(&self) -> (bool, Option<SyncDirection>) {
        let direction = match self.value("direction").as_str() {
            "Bidirectional" => Some(SyncDirection::Bidirectional),
            "Send only" => Some(SyncDirection::SendOnly),
            "Receive only" => Some(SyncDirection::ReceiveOnly),
            "Paused" => Some(SyncDirection::Paused),
            _ => None,
        };
        (self.flag("muted"), direction)
    }
}

pub fn text(key: &str, label: &str, value: impl ToString) -> FormField {
    FormField {
        key: key.into(),
        label: label.into(),
        value: value.to_string().into(),
        ..Default::default()
    }
}

pub fn check(key: &str, label: &str, value: bool) -> FormField {
    FormField {
        widget: 1,
        ..text(key, label, value)
    }
}

pub fn choice(key: &str, label: &str, value: &str, options: &[&str]) -> FormField {
    let options = options
        .iter()
        .copied()
        .map(SharedString::from)
        .collect::<Vec<_>>();
    FormField {
        widget: 2,
        options: Rc::new(VecModel::from(options)).into(),
        ..text(key, label, value)
    }
}

pub fn special(widget: i32, key: &str, label: &str, value: impl ToString) -> FormField {
    FormField {
        widget,
        ..text(key, label, value)
    }
}

pub fn settings(config: &AppConfig, section: usize) -> (&'static str, Vec<FormField>) {
    let ui = &config.ui;
    let formats = &config.formats;
    match section {
        0 => (
            "Appearance and startup",
            vec![
                choice(
                    "theme",
                    "Theme",
                    match ui.theme {
                        ThemeMode::Dark => "Dark",
                        ThemeMode::Light => "Light",
                        ThemeMode::System => "System",
                    },
                    &["Dark", "Light", "System"],
                ),
                check("tray", "Close to tray", ui.minimize_to_tray),
                check("minimized", "Start minimized", ui.start_minimized),
                check(
                    "notifications",
                    "Desktop notifications",
                    ui.notifications_enabled,
                ),
                check("autostart", "Launch at login", ui.autostart),
            ],
        ),
        1 => (
            "Clipboard formats and limits",
            vec![
                check("text", "Text", formats.text),
                check("html", "Rich text / HTML", formats.html),
                check("image", "Images", formats.image),
                check("files", "Files", formats.files),
                text(
                    "sync-limit",
                    "Auto-sync limit (MiB)",
                    formats.max_auto_sync_mb,
                ),
                text(
                    "image-limit",
                    "Inline image limit (MiB)",
                    formats.max_inline_image_mb,
                ),
                text("history-limit", "History limit", ui.history_limit),
                special(5, "download", "Download folder", &ui.download_dir),
            ],
        ),
        2 => (
            "Privacy filters",
            vec![
                check(
                    "passwords",
                    "Skip password managers",
                    config.privacy.skip_password_managers,
                ),
                special(
                    4,
                    "patterns",
                    "Blocked patterns",
                    config.privacy.blocked_patterns.join("\n"),
                ),
            ],
        ),
        _ => (
            "Device identity",
            vec![text(
                "device-name",
                "Device name",
                &config.identity.device_name,
            )],
        ),
    }
}

pub fn profile_form(
    profile: Option<&ConnectionProfile>,
    selected_mode: usize,
    generated_room: &str,
) -> (FormKind, Vec<FormField>) {
    let mut fields = vec![text(
        "name",
        "Name",
        profile.map_or("", |p| p.name.as_str()),
    )];
    let mode = match profile.map(|profile| &profile.kind) {
        Some(ConnectionProfileKind::DirectPeer {
            host,
            port,
            use_tls,
            cert_fingerprint,
            shared_secret,
        }) => {
            fields.extend(direct(
                host,
                *port,
                *use_tls,
                cert_fingerprint.as_deref(),
                shared_secret,
            ));
            0
        }
        Some(ConnectionProfileKind::ExternalHub {
            url,
            cert_fingerprint,
            room_secret,
        }) => {
            fields.extend(hub(url, cert_fingerprint.as_deref(), room_secret));
            1
        }
        Some(ConnectionProfileKind::WanRelay {
            relay_url,
            room_code,
        }) => {
            fields.extend(relay(relay_url, room_code));
            2
        }
        Some(ConnectionProfileKind::SshTunnel {
            ssh_host,
            ssh_port,
            ssh_user,
            identity_file,
            remote_host,
            remote_port,
            room_secret,
        }) => {
            fields.extend(ssh(
                ssh_host,
                *ssh_port,
                ssh_user.as_deref(),
                identity_file.as_deref(),
                remote_host,
                *remote_port,
                room_secret,
            ));
            3
        }
        None => {
            match selected_mode {
                0 => fields.extend(direct("", 48215, true, None, "")),
                1 => fields.extend(hub("", None, "")),
                2 => fields.extend(relay("", generated_room)),
                _ => fields.extend(ssh("", 22, None, None, "127.0.0.1", 48220, "")),
            }
            selected_mode
        }
    };
    let kind = FormKind::Profile {
        mode,
        id: profile.map_or_else(Uuid::new_v4, |p| p.id),
        enabled: profile.is_none_or(|p| p.enabled),
    };
    (kind, fields)
}

fn direct(
    host: &str,
    port: u16,
    tls: bool,
    fingerprint: Option<&str>,
    secret: &str,
) -> [FormField; 5] {
    [
        text("host", "Host or IP", host),
        text("port", "Port", port),
        check("tls", "Use TLS", tls),
        text("fingerprint", "TLS fingerprint", fingerprint.unwrap_or("")),
        special(3, "secret", "Shared secret", secret),
    ]
}

fn hub(url: &str, fingerprint: Option<&str>, secret: &str) -> [FormField; 3] {
    [
        text("host", "WebSocket URL", url),
        text("fingerprint", "TLS fingerprint", fingerprint.unwrap_or("")),
        special(3, "secret", "Room secret", secret),
    ]
}

fn relay(url: &str, room: &str) -> [FormField; 2] {
    [
        text("host", "Relay URL", url),
        special(3, "secret", "Room code", room),
    ]
}

fn ssh(
    host: &str,
    port: u16,
    user: Option<&str>,
    key: Option<&str>,
    remote: &str,
    remote_port: u16,
    secret: &str,
) -> [FormField; 7] {
    [
        text("host", "SSH host", host),
        text("port", "SSH port", port),
        text("user", "SSH user", user.unwrap_or("")),
        special(5, "key", "Identity file", key.unwrap_or("")),
        text("remote", "Remote host", remote),
        text("remote-port", "Remote port", remote_port),
        special(3, "secret", "Room secret", secret),
    ]
}
