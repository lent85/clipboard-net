use crate::{ClipRow, HistoryWindow};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use clipnet_core::engine::SyncEngine;
use clipnet_core::history::{HistoryEntry, HistoryItemKind};
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::{cell::RefCell, io::Cursor, rc::Rc, sync::Arc};
use tokio::{runtime::Handle, sync::watch};

pub struct Item {
    row: ClipRow,
    summary: slint::SharedString,
    search_text: String,
    thumbnail: Option<Arc<str>>,
    pinned: bool,
}

pub fn project(entries: Vec<HistoryEntry>) -> Arc<[Item]> {
    entries
        .into_iter()
        .map(|entry| {
            let kind = match entry.kind {
                HistoryItemKind::Text => "Text",
                HistoryItemKind::Html => "HTML",
                HistoryItemKind::Image => "Image",
                HistoryItemKind::Files => "Files",
            };
            let origin = if entry.pinned {
                format!("{} · Pinned", entry.origin_device_name)
            } else {
                entry.origin_device_name
            };
            let search_text = format!("{kind} {origin} {}", entry.text_preview).to_lowercase();
            let single_line = entry
                .text_preview
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let mut chars = single_line.chars();
            let mut summary: String = chars.by_ref().take(75).collect();
            if chars.next().is_some() {
                summary.push('…');
            }
            Item {
                row: ClipRow {
                    id: entry.id.to_string().into(),
                    kind: kind.into(),
                    origin: origin.into(),
                    preview: entry.text_preview.into(),
                },
                summary: summary.into(),
                search_text,
                thumbnail: entry.thumbnail_data_url.map(Arc::from),
                pinned: entry.pinned,
            }
        })
        .collect()
}

type PreviewRequest = Option<(String, Option<Arc<str>>)>;

struct View {
    items: Arc<[Item]>,
    query: String,
    preview: watch::Sender<PreviewRequest>,
}

impl View {
    fn refresh(&self, ui: &HistoryWindow) {
        let mut rows = Vec::new();
        let filter = ui.get_filter();
        for item in self.items.iter().filter(|item| {
            item.search_text.contains(&self.query)
                && match filter {
                    1 => item.row.kind.as_str() == "Text",
                    2 => item.row.kind.as_str() == "HTML",
                    3 => item.row.kind.as_str() == "Image",
                    4 => item.row.kind.as_str() == "Files",
                    5 => item.pinned,
                    _ => true,
                }
        }) {
            rows.push(ClipRow {
                preview: item.summary.clone(),
                ..item.row.clone()
            });
        }
        let previous = ui.get_selected().id;
        let selection = rows
            .iter()
            .find(|row| row.id == previous)
            .or_else(|| rows.first())
            .map(|row| row.id.clone())
            .unwrap_or_default();
        ui.set_rows(Rc::new(VecModel::from(rows)).into());
        self.select(ui, selection.as_str());
    }

    fn select(&self, ui: &HistoryWindow, id: &str) {
        if ui.get_selected().id.as_str() == id {
            return;
        }
        let item = self.items.iter().find(|item| item.row.id.as_str() == id);
        ui.set_selected(item.map(|item| item.row.clone()).unwrap_or_default());
        ui.set_thumbnail(Image::default());
        ui.set_feedback("".into());
        self.preview
            .send_replace(item.map(|item| (id.to_owned(), item.thumbnail.clone())));
    }
}

pub fn bind(
    ui: &HistoryWindow,
    runtime: &Handle,
    engine: Arc<SyncEngine>,
    mut entries: watch::Receiver<Arc<[Item]>>,
) -> Result<(), slint::EventLoopError> {
    let (preview, mut requests) = watch::channel::<PreviewRequest>(None);
    let (decoded, mut images) = watch::channel(None);
    runtime.spawn(async move {
        while requests.changed().await.is_ok() {
            let request = requests.borrow_and_update().clone();
            if let Some((id, data)) = request {
                let pixels = if let Some(data) = data {
                    tokio::task::spawn_blocking(move || decode_thumbnail(&data))
                        .await
                        .ok()
                        .flatten()
                } else {
                    None
                };
                let full_text = if let Ok(id) = uuid::Uuid::parse_str(&id) {
                    engine.get_history_inline_text(id).await
                } else {
                    None
                };
                decoded.send_replace(Some((id, pixels, full_text)));
            }
        }
    });

    let view = Rc::new(RefCell::new(View {
        items: entries.borrow_and_update().clone(),
        query: String::new(),
        preview,
    }));
    view.borrow().refresh(ui);

    let window = ui.as_weak();
    let search_view = view.clone();
    ui.on_searched(move |query| {
        if let Some(ui) = window.upgrade() {
            let mut view = search_view.borrow_mut();
            view.query = query.trim().to_lowercase();
            view.refresh(&ui);
        }
    });
    let window = ui.as_weak();
    let select_view = view.clone();
    ui.on_selected_row(move |id| {
        if let Some(ui) = window.upgrade() {
            select_view.borrow().select(&ui, id.as_str());
        }
    });
    let window = ui.as_weak();
    slint::spawn_local(async move {
        while entries.changed().await.is_ok() {
            let Some(ui) = window.upgrade() else { break };
            let mut view = view.borrow_mut();
            view.items = entries.borrow_and_update().clone();
            view.refresh(&ui);
        }
    })?;
    let window = ui.as_weak();
    slint::spawn_local(async move {
        while images.changed().await.is_ok() {
            let Some(ui) = window.upgrade() else { break };
            let decoded = images.borrow_and_update().clone();
            if let Some((id, pixels, full_text)) = decoded {
                if ui.get_selected().id.as_str() == id {
                    if let Some(pixels) = pixels {
                        ui.set_thumbnail(Image::from_rgba8(pixels));
                    }
                    if let Some(full_text) = full_text {
                        let mut selected = ui.get_selected();
                        selected.preview = full_text.into();
                        ui.set_selected(selected);
                    }
                }
            }
        }
    })?;
    Ok(())
}

fn decode_thumbnail(data: &str) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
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
    let rgba = reader.decode().ok()?.into_rgba8();
    Some(SharedPixelBuffer::clone_from_slice(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
    ))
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
        assert_eq!(image.row.kind.as_str(), "Image");
        let pixels = decode_thumbnail(image.thumbnail.as_deref().unwrap()).unwrap();
        assert_eq!((pixels.width(), pixels.height()), (320, 240));
        assert_eq!(
            items
                .iter()
                .filter(|item| item.search_text.contains("mục 99"))
                .count(),
            1
        );
    }
}
