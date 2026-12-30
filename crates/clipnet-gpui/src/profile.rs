use clipnet_core::config::{default_download_dir, AppConfig, AppPaths, ConfigError};
use directories::ProjectDirs;

pub const APP_NAME: &str = "ClipboardNet GPUI";
pub const APP_ID: &str = "io.clipboardnet.gpui";
pub const APP_VERSION: &str = env!("CLIPNET_APP_VERSION");
const LISTEN_PORT: u16 = 48219;
const HUB_PORT: u16 = 48222;

pub fn resolve() -> Result<AppPaths, ConfigError> {
    let dirs = project_dirs(APP_NAME)?;
    AppPaths::from_roots(dirs.config_dir().into(), dirs.data_dir().into())
}

fn project_dirs(name: &str) -> Result<ProjectDirs, ConfigError> {
    ProjectDirs::from("io", "clipboardnet", name).ok_or(ConfigError::NoAppDirs)
}

// The caller holds the GPUI profile lock. Existing settings always take precedence.
pub fn initialize(paths: &AppPaths) -> Result<(), ConfigError> {
    if !paths.config_file.try_exists()? {
        let mut config = AppConfig::default();
        config.identity.device_name.push_str(" (GPUI)");
        config.lan.listen_port = LISTEN_PORT;
        config.embedded_hub.port = HUB_PORT;
        config.ui.download_dir = default_download_dir()
            .with_file_name(APP_NAME)
            .to_string_lossy()
            .into_owned();
        config.save(&paths.config_file)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_version_is_populated_semver() {
        assert!(!APP_VERSION.is_empty());
        assert!(APP_VERSION.split('.').count() >= 3);
    }

    #[test]
    fn gpui_profile_is_isolated_from_tauri_and_slint_profiles() {
        let tauri = project_dirs("ClipboardNet").unwrap();
        let slint = project_dirs("ClipboardNet Slint").unwrap();
        let gpui = project_dirs(APP_NAME).unwrap();

        assert_ne!(tauri.config_dir(), gpui.config_dir());
        assert_ne!(tauri.data_dir(), gpui.data_dir());
        assert_ne!(slint.config_dir(), gpui.config_dir());
        assert_ne!(slint.data_dir(), gpui.data_dir());
    }

    #[test]
    fn new_profile_uses_dedicated_ports_downloads_and_identity() {
        let base = tempfile::tempdir().unwrap();
        let tauri =
            AppPaths::from_roots(base.path().join("tauri"), base.path().join("tauri")).unwrap();
        let slint =
            AppPaths::from_roots(base.path().join("slint"), base.path().join("slint")).unwrap();
        let gpui =
            AppPaths::from_roots(base.path().join("gpui"), base.path().join("gpui")).unwrap();

        let tauri_cfg = AppConfig::load_or_create(&tauri.config_file).unwrap();
        crate::profile::initialize(&gpui).unwrap();
        let mut gpui_cfg = AppConfig::load_or_create(&gpui.config_file).unwrap();
        let mut slint_cfg = AppConfig::load_or_create(&slint.config_file).unwrap();
        slint_cfg.lan.listen_port = 48217;
        slint_cfg.embedded_hub.port = 48221;

        assert_ne!(tauri_cfg.identity.device_id, gpui_cfg.identity.device_id);
        assert_ne!(tauri_cfg.lan.listen_port, gpui_cfg.lan.listen_port);
        assert_ne!(tauri_cfg.embedded_hub.port, gpui_cfg.embedded_hub.port);
        assert_ne!(slint_cfg.lan.listen_port, gpui_cfg.lan.listen_port);
        assert_ne!(slint_cfg.embedded_hub.port, gpui_cfg.embedded_hub.port);
        assert_ne!(tauri_cfg.ui.download_dir, gpui_cfg.ui.download_dir);
        assert_eq!(tauri_cfg.lan.udp_beacon_port, gpui_cfg.lan.udp_beacon_port);

        gpui_cfg.lan.listen_port = 40234;
        gpui_cfg.save(&gpui.config_file).unwrap();
        initialize(&gpui).unwrap();
        let reopened = AppConfig::load_or_create(&gpui.config_file).unwrap();
        assert_eq!(reopened.identity.device_id, gpui_cfg.identity.device_id);
        assert_eq!(reopened.lan.listen_port, 40234);
    }
}
