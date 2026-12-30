use base64::{engine::general_purpose::STANDARD, Engine as _};
use clipnet_core::history::{HistoryEntry, HistoryItemKind};
use gpui::RenderImage;
use image::{Frame, RgbaImage};
use smallvec::smallvec;
use std::{io::Cursor, sync::Arc};
use uuid::Uuid;

#[derive(Clone)]
pub struct HistoryItem {
    pub id: Uuid,
    pub kind: &'static str,
    pub origin_device_name: String,
    pub origin_os: String,
    pub is_local: bool,
    pub timestamp_ms: i64,
    pub byte_len: usize,
    pub preview: String,
    pub summary: String,
    pub search_text: String,
    pub thumbnail: Option<Arc<str>>,
    pub image_width: Option<u32>,
    pub image_height: Option<u32>,
    pub pinned: bool,
    pub has_files: bool,
    pub file_names: Vec<String>,
}

pub fn project(entries: Vec<HistoryEntry>) -> Arc<[HistoryItem]> {
    entries
        .into_iter()
        .map(|entry| {
            let kind = match entry.kind {
                HistoryItemKind::Text => "Text",
                HistoryItemKind::Html => "HTML",
                HistoryItemKind::Image => "Image",
                HistoryItemKind::Files => "Files",
            };
            let file_names_joined = entry.file_names.join(" ");
            let search_text = format!(
                "{kind} {} {} {file_names_joined}",
                entry.origin_device_name, entry.text_preview
            )
            .to_lowercase();
            let single_line = entry
                .text_preview
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let mut chars = single_line.chars();
            let mut summary: String = chars.by_ref().take(88).collect();
            if chars.next().is_some() {
                summary.push('…');
            }
            HistoryItem {
                id: entry.id,
                kind,
                origin_device_name: entry.origin_device_name,
                origin_os: entry.origin_os,
                is_local: entry.is_local,
                timestamp_ms: entry.timestamp_ms,
                byte_len: entry.byte_len,
                preview: entry.text_preview,
                summary,
                search_text,
                thumbnail: entry.thumbnail_data_url.map(Arc::from),
                image_width: entry.image_width,
                image_height: entry.image_height,
                pinned: entry.pinned,
                has_files: !entry.file_paths.is_empty(),
                file_names: entry.file_names,
            }
        })
        .collect()
}

pub fn filter_items(items: &[HistoryItem], query: &str, filter: usize) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            (q.is_empty() || item.search_text.contains(&q))
                && match filter {
                    1 => item.kind == "Text",
                    2 => item.kind == "HTML",
                    3 => item.kind == "Image",
                    4 => item.kind == "Files",
                    5 => item.pinned,
                    _ => true,
                }
        })
        .map(|(index, _)| index)
        .collect()
}

pub fn decode_thumbnail(data: &str) -> Option<Arc<RenderImage>> {
    let encoded = data.strip_prefix("data:image/png;base64,")?;
    if encoded.len() > 512 * 1024 {
        return None;
    }
    let bytes = STANDARD.decode(encoded).ok()?;
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(320);
    limits.max_image_height = Some(240);
    limits.max_alloc = Some(4 * 1024 * 1024);
    reader.limits(limits);
    let mut rgba = reader.decode().ok()?.into_rgba8();
    rgba_to_bgra_premultiplied(&mut rgba);
    Some(Arc::new(RenderImage::new(smallvec![Frame::new(rgba)])))
}

pub fn qr_image(uri: &str) -> Result<Arc<RenderImage>, String> {
    let code = qrcode::QrCode::new(uri.as_bytes()).map_err(|error| error.to_string())?;
    let width = code.width();
    let scale = 4_u32;
    let pad = 4_usize;
    let grid = width + pad * 2;
    let size = (grid as u32) * scale;
    let image = RgbaImage::from_fn(size, size, |px_x, px_y| {
        let x = (px_x / scale) as usize;
        let y = (px_y / scale) as usize;
        let dark = (pad..width + pad).contains(&x)
            && (pad..width + pad).contains(&y)
            && code[(x - pad, y - pad)] == qrcode::Color::Dark;
        if dark {
            image::Rgba([15, 23, 42, 255])
        } else {
            image::Rgba([255, 255, 255, 255])
        }
    });
    Ok(Arc::new(RenderImage::new(smallvec![Frame::new(image)])))
}

fn rgba_to_bgra_premultiplied(image: &mut RgbaImage) {
    for pixel in image.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        let alpha = a as u16;
        let pr = ((r as u16 * alpha) + 127) / 255;
        let pg = ((g as u16 * alpha) + 127) / 255;
        let pb = ((b as u16 * alpha) + 127) / 255;
        pixel.0 = [pb as u8, pg as u8, pr as u8, a];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clipnet_core::{config::AppPaths, engine::SyncEngine};

    #[tokio::test]
    async fn demo_history_provides_searchable_items_and_decodable_thumbnail() {
        let profile = tempfile::tempdir().unwrap();
        let paths =
            AppPaths::from_roots(profile.path().join("config"), profile.path().join("data"))
                .unwrap();
        crate::demo::prepare(&paths).await.unwrap();
        let engine = SyncEngine::start(paths, None, false).await.unwrap();

        let items = project(engine.get_history().await);
        engine.shutdown().await;
        assert_eq!(items.len(), 100);
        let image = items.first().unwrap();
        assert_eq!(image.kind, "Image");
        let rendered = decode_thumbnail(image.thumbnail.as_deref().unwrap()).unwrap();
        assert_eq!(rendered.size(0).width.0, 320);
        assert_eq!(rendered.size(0).height.0, 240);
        assert_eq!(filter_items(&items, "mục 99", 0).len(), 1);
        assert_eq!(filter_items(&items, "", 3).len(), 10);
    }

    #[test]
    fn qr_generates_valid_render_image() {
        let qr = qr_image("clipnet://hub?url=wss%3A%2F%2Fexample&secret=abc").unwrap();
        assert!(qr.size(0).width.0 > 0);
        assert_eq!(qr.size(0).width, qr.size(0).height);
    }
}
