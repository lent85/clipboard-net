use crate::profile::APP_NAME;
use clipnet_core::config::SyncDirection;
use clipnet_core::engine::{OverallStatus, TelemetrySnapshot};
use std::{
    error::Error,
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    time::Duration,
};
use tray_icon::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

pub struct Instance {
    _lock: File,
    pub signal: PathBuf,
}

impl Instance {
    pub fn acquire(data_dir: &Path, minimized: bool) -> Result<Option<Self>, Box<dyn Error>> {
        let lock = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(data_dir.join("instance.lock"))?;
        let signal = data_dir.join("instance.activate");
        match fs4::FileExt::try_lock(&lock) {
            Ok(()) => {
                let _ = fs::remove_file(&signal);
                Ok(Some(Self {
                    _lock: lock,
                    signal,
                }))
            }
            Err(fs4::TryLockError::WouldBlock) if minimized => Ok(None),
            Err(fs4::TryLockError::WouldBlock) => {
                // The signal has no payload. Only the owner of this user profile can
                // consume it and the sole effect is raising its existing window.
                match OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(&signal)
                {
                    Ok(_) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(error.into()),
                }
                for _ in 0..20 {
                    std::thread::sleep(Duration::from_millis(100));
                    if !signal.exists() {
                        return Ok(None);
                    }
                }
                Err(format!("{APP_NAME} is already running. Open its window from the tray.").into())
            }
            Err(fs4::TryLockError::Error(error)) => Err(error.into()),
        }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.signal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_instance_signals_owner_without_taking_profile_lock() {
        let profile = tempfile::tempdir().unwrap();
        let owner = Instance::acquire(profile.path(), false).unwrap().unwrap();
        let path = profile.path().to_owned();
        let second = std::thread::spawn(move || Instance::acquire(&path, false).unwrap().is_none());
        for _ in 0..100 {
            if owner.signal.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(owner.signal.is_file());
        assert!(Instance::acquire(profile.path(), true).unwrap().is_none());
        fs::remove_file(&owner.signal).unwrap();
        assert!(second.join().unwrap());
        drop(owner);
        assert!(Instance::acquire(profile.path(), false).unwrap().is_some());
    }
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    #[cfg(target_os = "linux")]
    let executable = std::env::var_os("APPIMAGE").map_or(executable, PathBuf::from);
    let mut builder = auto_launch::AutoLaunchBuilder::new();
    builder
        .set_app_name(APP_NAME)
        .set_app_path(&executable.to_string_lossy())
        .set_args(&["--minimized"]);
    #[cfg(target_os = "windows")]
    builder.set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser);
    let launcher = builder.build().map_err(|error| error.to_string())?;
    if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    }
    .map_err(|error| error.to_string())
}

pub fn notify(title: &str, body: &str) {
    if let Err(error) = notify_rust::Notification::new()
        .appname(APP_NAME)
        .summary(title)
        .body(body)
        .show()
    {
        eprintln!("{APP_NAME} notification failed: {error}");
    }
}

#[derive(Clone, Copy)]
pub enum TrayAction {
    Open,
    Pairs,
    Toggle,
    Direction(SyncDirection),
    Quit,
}

pub struct Tray {
    icon: TrayIcon,
    status: MenuItem,
    backend: MenuItem,
    pairs: MenuItem,
    pause: MenuItem,
    directions: [CheckMenuItem; 3],
    last_status: Option<OverallStatus>,
}

impl Tray {
    pub fn new(handler: fn(TrayAction)) -> Result<Self, Box<dyn Error>> {
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let action = match event.id.0.as_str() {
                "open" => TrayAction::Open,
                "pairs" => TrayAction::Pairs,
                "pause" => TrayAction::Toggle,
                "both" => TrayAction::Direction(SyncDirection::Bidirectional),
                "send" => TrayAction::Direction(SyncDirection::SendOnly),
                "receive" => TrayAction::Direction(SyncDirection::ReceiveOnly),
                "quit" => TrayAction::Quit,
                _ => return,
            };
            let _ = slint::invoke_from_event_loop(move || handler(action));
        }));
        TrayIconEvent::set_event_handler(Some(move |event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                let _ = slint::invoke_from_event_loop(move || handler(TrayAction::Open));
            }
        }));

        let status = MenuItem::new(format!("Starting {APP_NAME}"), false, None);
        let backend = MenuItem::new("Clipboard engine", false, None);
        let pairs = MenuItem::with_id("pairs", "Pair requests", false, None);
        let pause = MenuItem::with_id("pause", "Pause sync", true, None);
        let directions = [
            CheckMenuItem::with_id("both", "Bidirectional", true, true, None),
            CheckMenuItem::with_id("send", "Send only", true, false, None),
            CheckMenuItem::with_id("receive", "Receive only", true, false, None),
        ];
        let menu = Menu::with_items(&[
            &status,
            &backend,
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id("open", format!("Open {APP_NAME}"), true, None),
            &pairs,
            &pause,
            &directions[0],
            &directions[1],
            &directions[2],
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id("quit", format!("Quit {APP_NAME}"), true, None),
        ])?;
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(APP_NAME)
            .with_menu_on_left_click(cfg!(target_os = "macos"))
            .with_icon(status_icon(OverallStatus::Idle)?)
            .build()?;
        Ok(Self {
            icon,
            status,
            backend,
            pairs,
            pause,
            directions,
            last_status: None,
        })
    }

    pub fn refresh(&mut self, snapshot: &TelemetrySnapshot) {
        let status = format!(
            "{:?} · {} devices online",
            snapshot.overall_status, snapshot.connected_peers_count
        );
        self.status.set_text(&status);
        self.backend.set_text(format!(
            "Engine: {}",
            snapshot.clipboard_health.backend_name
        ));
        self.pairs
            .set_text(format!("Pair requests ({})", snapshot.pending_pairs_count));
        self.pairs.set_enabled(snapshot.pending_pairs_count > 0);
        self.pause
            .set_text(if snapshot.sync_direction == SyncDirection::Paused {
                "Resume sync"
            } else {
                "Pause sync"
            });
        for (item, direction) in self.directions.iter().zip([
            SyncDirection::Bidirectional,
            SyncDirection::SendOnly,
            SyncDirection::ReceiveOnly,
        ]) {
            item.set_checked(snapshot.sync_direction == direction);
        }
        if self.last_status != Some(snapshot.overall_status) {
            if let Ok(icon) = status_icon(snapshot.overall_status) {
                let _ = self.icon.set_icon(Some(icon));
            }
            self.last_status = Some(snapshot.overall_status);
        }
        let _ = self
            .icon
            .set_tooltip(Some(format!("{APP_NAME} · {status}")));
    }
}

fn status_icon(status: OverallStatus) -> Result<Icon, Box<dyn Error>> {
    let mut icon = image::load_from_memory(include_bytes!("../icons/32x32.png"))?.into_rgba8();
    let color = match status {
        OverallStatus::Connected => [52, 211, 153, 255],
        OverallStatus::Syncing => [34, 211, 238, 255],
        OverallStatus::Paused => [251, 191, 36, 255],
        OverallStatus::Reconnecting => [251, 146, 60, 255],
        OverallStatus::Error => [248, 113, 113, 255],
        OverallStatus::Idle => [148, 163, 184, 255],
    };
    for y in 19_i32..=31 {
        for x in 19_i32..=31 {
            let radius = (x - 25).pow(2) + (y - 25).pow(2);
            if radius <= 36 {
                let rgba = if radius <= 20 {
                    color
                } else {
                    [15, 23, 42, 255]
                };
                icon.put_pixel(x as u32, y as u32, image::Rgba(rgba));
            }
        }
    }
    let (width, height) = icon.dimensions();
    Ok(Icon::from_rgba(icon.into_raw(), width, height)?)
}
