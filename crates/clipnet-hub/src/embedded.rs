use crate::{HubConfig, HubHandle, HubServer};
use async_trait::async_trait;
use clipnet_core::config::EmbeddedHubConfig;
use clipnet_core::transport::{EmbeddedHubHandle, EmbeddedHubProvider};
use std::path::PathBuf;

pub struct DesktopHubProvider;

struct DesktopHub(HubHandle);

#[async_trait]
impl EmbeddedHubHandle for DesktopHub {
    fn tls_fingerprint(&self) -> Option<String> {
        self.0.tls_fingerprint.clone()
    }

    fn client_count(&self) -> usize {
        self.0.client_count()
    }

    fn bound_port(&self) -> u16 {
        self.0.bound_addr.port()
    }

    async fn shutdown(&self) {
        self.0.shutdown();
    }
}

#[async_trait]
impl EmbeddedHubProvider for DesktopHubProvider {
    async fn start(
        &self,
        config: EmbeddedHubConfig,
        cert_dir: PathBuf,
        server_name: String,
    ) -> Result<Box<dyn EmbeddedHubHandle>, String> {
        let bind_addr = format!("{}:{}", config.bind_addr.trim(), config.port)
            .parse()
            .map_err(|error| format!("Invalid bind address: {error}"))?;
        let handle = HubServer::start(HubConfig {
            bind_addr,
            use_tls: config.use_tls,
            cert_dir,
            hub_secret: Some(config.room_secret),
            server_name,
        })
        .await?;
        Ok(Box::new(DesktopHub(handle)))
    }
}
