use clipnet_core::clipboard::ClipboardPayload;
use clipnet_core::config::{AppConfig, AppPaths};
use clipnet_core::history::{HistoryOrigin, HistoryStore};
use std::error::Error;
use std::io::Cursor;

pub async fn prepare(paths: &AppPaths) -> Result<(), Box<dyn Error>> {
    let mut config = AppConfig::default();
    config.lan.enabled = false;
    config.ui.download_dir = paths.data_dir.join("downloads").to_string_lossy().into();
    config.save(&paths.config_file)?;

    let history = HistoryStore::load_or_create(paths.history_file.clone(), paths.blobs_dir.clone());
    let origin = HistoryOrigin {
        device_id: config.identity.device_id,
        device_name: "Demo device".into(),
        os: config.identity.os,
        is_local: true,
    };
    let picture = image::RgbImage::from_fn(320, 240, |x, y| {
        let shade = ((x + y) / 3) as u8;
        image::Rgb([25, shade, 170])
    });
    let mut png = Cursor::new(Vec::new());
    picture.write_to(&mut png, image::ImageFormat::Png)?;
    let png = png.into_inner();
    for number in 1..=100 {
        let payload = if number % 10 == 0 {
            ClipboardPayload::Image {
                png_bytes: png.clone(),
                width: 320,
                height: 240,
            }
        } else {
            ClipboardPayload::Text(format!("Mục {number} · Clipboard history sample {number}"))
        };
        history
            .add_entry(&payload, format!("demo-{number}"), origin.clone(), 100)
            .await;
    }
    Ok(())
}
