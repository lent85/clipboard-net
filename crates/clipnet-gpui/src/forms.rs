use crate::{input::TextInput, theme::Palette};
use clipnet_core::config::{
    AppConfig, ConnectionProfile, ConnectionProfileKind, EmbeddedHubConfig, LanDiscoveryConfig,
    SyncDirection, ThemeMode,
};
use gpui::{App, AppContext, Entity, RenderImage};
use std::sync::Arc;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    QrModal,
    Confirm,
}

pub enum FieldWidget {
    Text {
        input: Entity<TextInput>,
        browse: bool,
    },
    Checkbox {
        checked: bool,
    },
    Choice {
        options: Vec<&'static str>,
        dynamic_options: Vec<String>,
        selected: String,
    },
}

pub struct FormField {
    pub key: &'static str,
    pub label: &'static str,
    pub widget: FieldWidget,
}

pub struct FormState {
    pub kind: FormKind,
    pub title: &'static str,
    pub submit_label: &'static str,
    pub note: String,
    pub aux_label: Option<&'static str>,
    pub can_test: bool,
    pub detected_fingerprint: Option<String>,
    pub qr_image: Option<Arc<RenderImage>>,
    pub fields: Vec<FormField>,
}

impl FormState {
    pub fn value(&self, key: &str, cx: &App) -> String {
        let Some(field) = self.fields.iter().find(|field| field.key == key) else {
            return String::new();
        };
        match &field.widget {
            FieldWidget::Text { input, .. } => input.read(cx).value().to_owned(),
            FieldWidget::Checkbox { checked } => {
                if *checked {
                    "true".into()
                } else {
                    "false".into()
                }
            }
            FieldWidget::Choice { selected, .. } => selected.clone(),
        }
    }

    pub fn set_text_value(&mut self, key: &str, value: &str, cx: &mut App) {
        if let Some(field) = self.fields.iter().find(|field| field.key == key) {
            if let FieldWidget::Text { input, .. } = &field.widget {
                input.update(cx, |input, cx| input.set_value(value, cx));
            }
        }
    }

    pub fn toggle_checkbox(&mut self, key: &str) {
        if let Some(field) = self.fields.iter_mut().find(|field| field.key == key) {
            if let FieldWidget::Checkbox { checked } = &mut field.widget {
                *checked = !*checked;
            }
        }
    }

    pub fn set_choice(&mut self, key: &str, value: String) {
        if let Some(field) = self.fields.iter_mut().find(|field| field.key == key) {
            if let FieldWidget::Choice { selected, .. } = &mut field.widget {
                *selected = value;
            }
        }
    }

    fn flag(&self, key: &str, cx: &App) -> bool {
        self.value(key, cx) == "true"
    }

    fn optional(&self, key: &str, cx: &App) -> Option<String> {
        let value = self.value(key, cx).trim().to_owned();
        (!value.is_empty()).then_some(value)
    }

    fn required(&self, key: &str, label: &str, cx: &App) -> Result<String, String> {
        self.optional(key, cx)
            .ok_or_else(|| format!("{label} is required"))
    }

    fn number<T: std::str::FromStr + PartialEq + Default>(
        &self,
        key: &str,
        label: &str,
        cx: &App,
    ) -> Result<T, String> {
        let number = self
            .value(key, cx)
            .trim()
            .parse::<T>()
            .map_err(|_| format!("Enter a valid {label}"))?;
        if number == T::default() {
            return Err(format!("{label} must be greater than zero"));
        }
        Ok(number)
    }

    pub fn profile(&self, cx: &App) -> Result<ConnectionProfile, String> {
        let FormKind::Profile { mode, id, enabled } = self.kind else {
            return Err("No connection is being edited".into());
        };
        Ok(ConnectionProfile {
            id,
            name: self.required("name", "Connection name", cx)?,
            enabled,
            kind: match mode {
                0 => ConnectionProfileKind::DirectPeer {
                    host: self.required("host", "Host", cx)?,
                    port: self.number("port", "port", cx)?,
                    use_tls: self.flag("tls", cx),
                    cert_fingerprint: self.optional("fingerprint", cx),
                    shared_secret: self.required("secret", "Shared secret", cx)?,
                },
                1 => ConnectionProfileKind::ExternalHub {
                    url: self.required("host", "WebSocket URL", cx)?,
                    cert_fingerprint: self.optional("fingerprint", cx),
                    room_secret: self.required("secret", "Room secret", cx)?,
                },
                2 => ConnectionProfileKind::WanRelay {
                    relay_url: self.required("host", "Relay URL", cx)?,
                    room_code: self.required("secret", "Room code", cx)?,
                },
                _ => ConnectionProfileKind::SshTunnel {
                    ssh_host: self.required("host", "SSH host", cx)?,
                    ssh_port: self.number("port", "SSH port", cx)?,
                    ssh_user: self.optional("user", cx),
                    identity_file: self.optional("key", cx),
                    remote_host: self.required("remote", "Remote host", cx)?,
                    remote_port: self.number("remote-port", "remote port", cx)?,
                    room_secret: self.required("secret", "Room secret", cx)?,
                },
            },
        })
    }

    pub fn lan(&self, cx: &App) -> Result<LanDiscoveryConfig, String> {
        Ok(LanDiscoveryConfig {
            enabled: self.flag("enabled", cx),
            listen_port: self.number("listen", "TCP port", cx)?,
            udp_beacon_port: self.number("udp", "UDP port", cx)?,
            broadcast_interface: self.optional("interface", cx),
            ignore_docker_interfaces: self.flag("docker", cx),
            ignored_ipv4_cidrs: self
                .value("cidrs", cx)
                .split(|ch: char| ch == ',' || ch.is_whitespace())
                .filter(|part| !part.is_empty())
                .map(|part| {
                    part.parse()
                        .map_err(|_| format!("Invalid IPv4 CIDR: {part}"))
                })
                .collect::<Result<_, _>>()?,
        })
    }

    pub fn hub(&self, cx: &App) -> Result<EmbeddedHubConfig, String> {
        Ok(EmbeddedHubConfig {
            enabled: self.flag("enabled", cx),
            bind_addr: self.required("host", "Bind address", cx)?,
            port: self.number("port", "hub port", cx)?,
            use_tls: self.flag("tls", cx),
            room_secret: self.required("secret", "Room secret", cx)?,
        })
    }

    pub fn update_settings(
        &self,
        mut config: AppConfig,
        section: usize,
        cx: &App,
    ) -> Result<AppConfig, String> {
        match section {
            0 => {
                config.ui.theme = match self.value("theme", cx).as_str() {
                    "Light" => ThemeMode::Light,
                    "System" => ThemeMode::System,
                    _ => ThemeMode::Dark,
                };
                config.ui.minimize_to_tray = self.flag("tray", cx);
                config.ui.start_minimized = self.flag("minimized", cx);
                config.ui.notifications_enabled = self.flag("notifications", cx);
                config.ui.autostart = self.flag("autostart", cx);
            }
            1 => {
                config.formats.text = self.flag("text", cx);
                config.formats.html = self.flag("html", cx);
                config.formats.image = self.flag("image", cx);
                config.formats.files = self.flag("files", cx);
                config.formats.max_auto_sync_mb =
                    self.number("sync-limit", "auto-sync limit", cx)?;
                config.formats.max_inline_image_mb =
                    self.number("image-limit", "inline image limit", cx)?;
                config.ui.history_limit = self.number("history-limit", "history limit", cx)?;
                config.ui.download_dir = self.required("download", "Download folder", cx)?;
            }
            2 => {
                config.privacy.skip_password_managers = self.flag("passwords", cx);
                config.privacy.blocked_patterns = self
                    .value("patterns", cx)
                    .lines()
                    .map(str::trim)
                    .filter(|pattern| !pattern.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            _ => config.identity.device_name = self.required("device-name", "Device name", cx)?,
        }
        Ok(config)
    }

    pub fn peer_settings(&self, cx: &App) -> (bool, Option<SyncDirection>) {
        let direction = match self.value("direction", cx).as_str() {
            "Bidirectional" => Some(SyncDirection::Bidirectional),
            "Send only" => Some(SyncDirection::SendOnly),
            "Receive only" => Some(SyncDirection::ReceiveOnly),
            "Paused" => Some(SyncDirection::Paused),
            _ => None,
        };
        (self.flag("muted", cx), direction)
    }
}

fn text_field(
    cx: &mut App,
    palette: Palette,
    key: &'static str,
    label: &'static str,
    value: impl ToString,
    multiline: bool,
    browse: bool,
) -> FormField {
    let initial = value.to_string();
    let input = cx.new(|cx| TextInput::new(cx, label, initial, multiline, palette));
    FormField {
        key,
        label,
        widget: FieldWidget::Text { input, browse },
    }
}

fn check_field(key: &'static str, label: &'static str, checked: bool) -> FormField {
    FormField {
        key,
        label,
        widget: FieldWidget::Checkbox { checked },
    }
}

fn choice_field(
    key: &'static str,
    label: &'static str,
    selected: impl Into<String>,
    options: &'static [&'static str],
) -> FormField {
    FormField {
        key,
        label,
        widget: FieldWidget::Choice {
            options: options.to_vec(),
            dynamic_options: Vec::new(),
            selected: selected.into(),
        },
    }
}

pub fn confirm(
    kind: FormKind,
    title: &'static str,
    note: impl Into<String>,
    submit_label: &'static str,
) -> FormState {
    FormState {
        kind,
        title,
        submit_label,
        note: note.into(),
        aux_label: None,
        can_test: false,
        detected_fingerprint: None,
        qr_image: None,
        fields: Vec::new(),
    }
}

pub fn settings(config: &AppConfig, section: usize, palette: Palette, cx: &mut App) -> FormState {
    let ui = &config.ui;
    let formats = &config.formats;
    let (title, fields) = match section {
        0 => (
            "Appearance & Startup",
            vec![
                choice_field(
                    "theme",
                    "Theme",
                    match ui.theme {
                        ThemeMode::Dark => "Dark",
                        ThemeMode::Light => "Light",
                        ThemeMode::System => "System",
                    },
                    &["Dark", "Light", "System"],
                ),
                check_field("tray", "Close to system tray", ui.minimize_to_tray),
                check_field("minimized", "Start minimized to tray", ui.start_minimized),
                check_field(
                    "notifications",
                    "Desktop notifications",
                    ui.notifications_enabled,
                ),
                check_field("autostart", "Launch at login", ui.autostart),
            ],
        ),
        1 => (
            "Clipboard Formats & Limits",
            vec![
                check_field("text", "Plain text", formats.text),
                check_field("html", "Rich text / HTML", formats.html),
                check_field("image", "Images (PNG)", formats.image),
                check_field("files", "Files & folders", formats.files),
                text_field(
                    cx,
                    palette,
                    "sync-limit",
                    "Auto-sync limit (MiB)",
                    formats.max_auto_sync_mb,
                    false,
                    false,
                ),
                text_field(
                    cx,
                    palette,
                    "image-limit",
                    "Inline image limit (MiB)",
                    formats.max_inline_image_mb,
                    false,
                    false,
                ),
                text_field(
                    cx,
                    palette,
                    "history-limit",
                    "History limit",
                    ui.history_limit,
                    false,
                    false,
                ),
                text_field(
                    cx,
                    palette,
                    "download",
                    "Download folder",
                    &ui.download_dir,
                    false,
                    true,
                ),
            ],
        ),
        2 => (
            "Privacy Filters",
            vec![
                check_field(
                    "passwords",
                    "Skip password managers",
                    config.privacy.skip_password_managers,
                ),
                text_field(
                    cx,
                    palette,
                    "patterns",
                    "Blocked regex patterns (one per line)",
                    config.privacy.blocked_patterns.join("\n"),
                    true,
                    false,
                ),
            ],
        ),
        _ => (
            "Device Identity",
            vec![text_field(
                cx,
                palette,
                "device-name",
                "Device name",
                &config.identity.device_name,
                false,
                false,
            )],
        ),
    };
    FormState {
        kind: FormKind::Settings(section),
        title,
        submit_label: "Save",
        note: String::new(),
        aux_label: None,
        can_test: false,
        detected_fingerprint: None,
        qr_image: None,
        fields,
    }
}

pub fn lan(config: &AppConfig, palette: Palette, cx: &mut App) -> FormState {
    let lan = &config.lan;
    FormState {
        kind: FormKind::Lan,
        title: "LAN Auto-Discovery",
        submit_label: "Save",
        note: String::new(),
        aux_label: None,
        can_test: false,
        detected_fingerprint: None,
        qr_image: None,
        fields: vec![
            check_field("enabled", "Enable LAN discovery", lan.enabled),
            text_field(
                cx,
                palette,
                "listen",
                "TCP port",
                lan.listen_port,
                false,
                false,
            ),
            text_field(
                cx,
                palette,
                "udp",
                "UDP beacon port",
                lan.udp_beacon_port,
                false,
                false,
            ),
            text_field(
                cx,
                palette,
                "interface",
                "Broadcast interface (optional)",
                lan.broadcast_interface.as_deref().unwrap_or(""),
                false,
                false,
            ),
            check_field(
                "docker",
                "Ignore Docker adapters",
                lan.ignore_docker_interfaces,
            ),
            text_field(
                cx,
                palette,
                "cidrs",
                "Ignored IPv4 CIDRs",
                lan.ignored_ipv4_cidrs
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("\n"),
                true,
                false,
            ),
        ],
    }
}

pub fn hub(config: &AppConfig, palette: Palette, cx: &mut App) -> FormState {
    let hub = &config.embedded_hub;
    FormState {
        kind: FormKind::Hub,
        title: "Embedded Hub",
        submit_label: "Save",
        note: String::new(),
        aux_label: Some("Copy secret"),
        can_test: false,
        detected_fingerprint: None,
        qr_image: None,
        fields: vec![
            check_field("enabled", "Enable embedded hub", hub.enabled),
            text_field(
                cx,
                palette,
                "host",
                "Bind address",
                &hub.bind_addr,
                false,
                false,
            ),
            text_field(cx, palette, "port", "Port", hub.port, false, false),
            check_field("tls", "Use TLS", hub.use_tls),
            text_field(
                cx,
                palette,
                "secret",
                "Room secret",
                &hub.room_secret,
                false,
                false,
            ),
        ],
    }
}

pub fn choose_profile() -> FormState {
    FormState {
        kind: FormKind::ChooseProfile,
        title: "New Connection",
        submit_label: "Continue",
        note: String::new(),
        aux_label: None,
        can_test: false,
        detected_fingerprint: None,
        qr_image: None,
        fields: vec![choice_field(
            "mode",
            "Connection type",
            PROFILE_TYPES[0],
            &PROFILE_TYPES,
        )],
    }
}

pub fn profile(
    profile: Option<&ConnectionProfile>,
    selected_mode: usize,
    generated_room: &str,
    palette: Palette,
    cx: &mut App,
) -> FormState {
    let mut fields = vec![text_field(
        cx,
        palette,
        "name",
        "Connection name",
        profile.map_or("", |p| p.name.as_str()),
        false,
        false,
    )];
    let mode = match profile.map(|profile| &profile.kind) {
        Some(ConnectionProfileKind::DirectPeer {
            host,
            port,
            use_tls,
            cert_fingerprint,
            shared_secret,
        }) => {
            fields.extend(direct_fields(
                cx,
                palette,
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
            fields.extend(hub_fields(
                cx,
                palette,
                url,
                cert_fingerprint.as_deref(),
                room_secret,
            ));
            1
        }
        Some(ConnectionProfileKind::WanRelay {
            relay_url,
            room_code,
        }) => {
            fields.extend(relay_fields(cx, palette, relay_url, room_code));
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
            fields.extend(ssh_fields(
                cx,
                palette,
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
                0 => fields.extend(direct_fields(cx, palette, "", 48215, true, None, "")),
                1 => fields.extend(hub_fields(cx, palette, "", None, "")),
                2 => fields.extend(relay_fields(cx, palette, "", generated_room)),
                _ => fields.extend(ssh_fields(
                    cx,
                    palette,
                    "",
                    22,
                    None,
                    None,
                    "127.0.0.1",
                    48220,
                    "",
                )),
            }
            selected_mode
        }
    };
    let kind = FormKind::Profile {
        mode,
        id: profile.map_or_else(Uuid::new_v4, |p| p.id),
        enabled: profile.is_none_or(|p| p.enabled),
    };
    FormState {
        kind,
        title: if profile.is_some() {
            "Edit Connection"
        } else {
            PROFILE_TYPES[mode.min(PROFILE_TYPES.len() - 1)]
        },
        submit_label: "Save",
        note: String::new(),
        aux_label: (mode == 2).then_some("New room code"),
        can_test: true,
        detected_fingerprint: None,
        qr_image: None,
        fields,
    }
}

pub fn peer(peer_id: Uuid, muted: bool, direction: Option<SyncDirection>) -> FormState {
    let idx = match direction {
        None => 0,
        Some(SyncDirection::Bidirectional) => 1,
        Some(SyncDirection::SendOnly) => 2,
        Some(SyncDirection::ReceiveOnly) => 3,
        Some(SyncDirection::Paused) => 4,
    };
    FormState {
        kind: FormKind::Peer(peer_id),
        title: "Device Sync Settings",
        submit_label: "Save",
        note: String::new(),
        aux_label: None,
        can_test: false,
        detected_fingerprint: None,
        qr_image: None,
        fields: vec![
            check_field("muted", "Mute this device", muted),
            choice_field("direction", "Sync direction", DIRECTIONS[idx], &DIRECTIONS),
        ],
    }
}

pub fn import_uri(palette: Palette, cx: &mut App) -> FormState {
    FormState {
        kind: FormKind::Import,
        title: "Import Invite URI",
        submit_label: "Import",
        note: "Paste a clipnet://hub?... or clipnet://relay?... URI".into(),
        aux_label: None,
        can_test: false,
        detected_fingerprint: None,
        qr_image: None,
        fields: vec![text_field(
            cx,
            palette,
            "uri",
            "Invite URI",
            "",
            true,
            false,
        )],
    }
}

pub fn qr_modal(
    uri: &str,
    qr_image: Option<Arc<RenderImage>>,
    palette: Palette,
    cx: &mut App,
) -> FormState {
    FormState {
        kind: FormKind::QrModal,
        title: "Quick Share & Import Invite URI",
        submit_label: "Import",
        note: "Share this invite URI with your other Ubuntu or Windows machine for instant setup."
            .into(),
        aux_label: None,
        can_test: false,
        detected_fingerprint: None,
        qr_image,
        fields: vec![
            text_field(cx, palette, "share_uri", "Invite URI", uri, false, false),
            text_field(
                cx,
                palette,
                "import_uri",
                "clipnet://hub?... or clipnet://relay?...",
                "",
                false,
                false,
            ),
        ],
    }
}

fn direct_fields(
    cx: &mut App,
    palette: Palette,
    host: &str,
    port: u16,
    tls: bool,
    fingerprint: Option<&str>,
    secret: &str,
) -> Vec<FormField> {
    vec![
        text_field(cx, palette, "host", "Host or IP", host, false, false),
        text_field(cx, palette, "port", "Port", port, false, false),
        check_field("tls", "Use TLS", tls),
        text_field(
            cx,
            palette,
            "fingerprint",
            "TLS fingerprint (optional)",
            fingerprint.unwrap_or(""),
            false,
            false,
        ),
        text_field(cx, palette, "secret", "Shared secret", secret, false, false),
    ]
}

fn hub_fields(
    cx: &mut App,
    palette: Palette,
    url: &str,
    fingerprint: Option<&str>,
    secret: &str,
) -> Vec<FormField> {
    vec![
        text_field(cx, palette, "host", "WebSocket URL", url, false, false),
        text_field(
            cx,
            palette,
            "fingerprint",
            "TLS fingerprint (optional)",
            fingerprint.unwrap_or(""),
            false,
            false,
        ),
        text_field(cx, palette, "secret", "Room secret", secret, false, false),
    ]
}

fn relay_fields(cx: &mut App, palette: Palette, url: &str, room: &str) -> Vec<FormField> {
    vec![
        text_field(cx, palette, "host", "Relay URL", url, false, false),
        text_field(cx, palette, "secret", "Room code", room, false, false),
    ]
}

#[allow(clippy::too_many_arguments)]
fn ssh_fields(
    cx: &mut App,
    palette: Palette,
    host: &str,
    port: u16,
    user: Option<&str>,
    key: Option<&str>,
    remote: &str,
    remote_port: u16,
    secret: &str,
) -> Vec<FormField> {
    vec![
        text_field(cx, palette, "host", "SSH host", host, false, false),
        text_field(cx, palette, "port", "SSH port", port, false, false),
        text_field(
            cx,
            palette,
            "user",
            "SSH user (optional)",
            user.unwrap_or(""),
            false,
            false,
        ),
        text_field(
            cx,
            palette,
            "key",
            "Identity file (optional)",
            key.unwrap_or(""),
            false,
            true,
        ),
        text_field(cx, palette, "remote", "Remote host", remote, false, false),
        text_field(
            cx,
            palette,
            "remote-port",
            "Remote port",
            remote_port,
            false,
            false,
        ),
        text_field(cx, palette, "secret", "Room secret", secret, false, false),
    ]
}
