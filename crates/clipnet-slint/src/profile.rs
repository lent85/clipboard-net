use clipnet_core::config::{default_download_dir, AppConfig, AppPaths, ConfigError};
use directories::ProjectDirs;

pub const APP_NAME: &str = "ClipboardNet Slint";
const LISTEN_PORT: u16 = 48217;
const HUB_PORT: u16 = 48221;

pub fn resolve() -> Result<AppPaths, ConfigError> {
    let dirs = project_dirs(APP_NAME)?;
    AppPaths::from_roots(dirs.config_dir().into(), dirs.data_dir().into())
}

fn project_dirs(name: &str) -> Result<ProjectDirs, ConfigError> {
    ProjectDirs::from("io", "clipboardnet", name).ok_or(ConfigError::NoAppDirs)
}

// The caller holds the Slint profile lock. Existing settings always take precedence.
pub fn initialize(paths: &AppPaths) -> Result<(), ConfigError> {
    if !paths.config_file.try_exists()? {
        let mut config = AppConfig::default();
        config.identity.device_name.push_str(" (Slint)");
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
    fn the_slint_profile_does_not_resolve_to_the_legacy_profile() {
        let legacy = project_dirs("ClipboardNet").unwrap();
        let slint = project_dirs(APP_NAME).unwrap();

        assert_ne!(legacy.config_dir(), slint.config_dir());
        assert_ne!(legacy.data_dir(), slint.data_dir());
    }

    #[test]
    fn new_profile_uses_its_own_ports_downloads_and_identity() {
        let base = tempfile::tempdir().unwrap();
        let legacy =
            AppPaths::from_roots(base.path().join("legacy"), base.path().join("legacy")).unwrap();
        let slint =
            AppPaths::from_roots(base.path().join("slint"), base.path().join("slint")).unwrap();
        let _legacy_lock = crate::platform::Instance::acquire(&legacy.data_dir, false)
            .unwrap()
            .unwrap();
        let _slint_lock = crate::platform::Instance::acquire(&slint.data_dir, false)
            .unwrap()
            .unwrap();
        let legacy_config = AppConfig::load_or_create(&legacy.config_file).unwrap();
        initialize(&slint).unwrap();
        let mut slint_config = AppConfig::load_or_create(&slint.config_file).unwrap();

        assert_ne!(
            legacy_config.identity.device_id,
            slint_config.identity.device_id
        );
        assert_ne!(legacy_config.lan.listen_port, slint_config.lan.listen_port);
        assert_ne!(
            legacy_config.embedded_hub.port,
            slint_config.embedded_hub.port
        );
        assert_ne!(legacy_config.ui.download_dir, slint_config.ui.download_dir);
        assert_eq!(
            legacy_config.lan.udp_beacon_port,
            slint_config.lan.udp_beacon_port
        );

        slint_config.lan.listen_port = 40123;
        slint_config.save(&slint.config_file).unwrap();
        initialize(&slint).unwrap();
        let reopened = AppConfig::load_or_create(&slint.config_file).unwrap();
        assert_eq!(reopened.identity.device_id, slint_config.identity.device_id);
        assert_eq!(reopened.lan.listen_port, 40123);
    }
}
