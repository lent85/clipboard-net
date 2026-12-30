use crate::{
    forms::{self, FieldWidget, FormKind, FormState},
    history::{self, HistoryItem},
    input::{TextInput, TextInputEvent},
    jobs::{self, Job, Outcome},
    platform::{Instance, Tray, TrayAction},
    profile,
    theme::Palette,
    views,
};
use clipnet_core::{
    config::{AppConfig, SyncDirection},
    discovery::LocalInterfaceInfo,
    engine::{EngineEvent, SyncEngine, TelemetrySnapshot},
    transfer::TransferInfo,
    transport::{
        p2p_server::IncomingPairUi, ConnectionTestResult, OutboundPairInfo, OutboundPairState,
    },
};
use gpui::{
    actions, div, prelude::*, px, size, App, Bounds, Context, Entity, ExternalPaths, FocusHandle,
    Focusable, Global, KeyBinding, QuitMode, RenderImage, ScrollHandle, Subscription,
    UniformListScrollHandle, Window, WindowBounds, WindowHandle, WindowOptions,
};
use std::{collections::HashMap, sync::Arc, time::Duration};
use tokio::{runtime::Handle, sync::broadcast};
use uuid::Uuid;

actions!(clipnet_window, [CloseDialog]);

pub fn register_keybindings(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", CloseDialog, None)]);
}

struct DesktopState(Entity<Desktop>);

impl Global for DesktopState {}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastLevel {
    Success,
    Info,
    Error,
}

#[derive(Clone)]
pub struct ToastItem {
    pub id: Uuid,
    pub level: ToastLevel,
    pub title: String,
    pub message: String,
    pub open_pairs: bool,
}

pub struct Desktop {
    pub engine: Arc<SyncEngine>,
    pub runtime: Handle,
    pub config: AppConfig,
    pub snapshot: TelemetrySnapshot,
    pub transfers: Vec<TransferInfo>,
    pub pairs: Vec<IncomingPairUi>,
    pub outbound: Option<OutboundPairInfo>,
    pub outbound_modal_dismissed: bool,
    pub local_ips: Vec<LocalInterfaceInfo>,
    pub history_items: Arc<[HistoryItem]>,
    pub selected_history_id: Option<Uuid>,
    pub selected_full_text: Option<(Uuid, String)>,
    pub selected_thumbnail: Option<(Uuid, Arc<RenderImage>)>,
    pub query: String,
    pub filter: usize,
    pub clear_peers: bool,
    pub tab: usize,
    pub pairs_menu_open: bool,
    pub health_popover_open: bool,
    pub toasts: Vec<ToastItem>,
    pub copied_key: Option<String>,
    pub profile_test_results: HashMap<Uuid, ConnectionTestResult>,
    pub testing_profile_id: Option<Uuid>,
    pub busy: bool,
    pub demo: bool,
    pub quitting: bool,
    pub tray: Option<Tray>,
    pub window: Option<WindowHandle<MainView>>,
    pub opening_window: bool,
    pub form: Option<FormState>,
    pub confirmation: Option<Job>,
    pub pair_address_draft: String,
    pub pair_pin_draft: String,
    pub preview_epoch: u64,
    pub job_task: Option<tokio::task::JoinHandle<()>>,
}

impl Desktop {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        engine: Arc<SyncEngine>,
        runtime: Handle,
        config: AppConfig,
        snapshot: TelemetrySnapshot,
        history_items: Arc<[HistoryItem]>,
        transfers: Vec<TransferInfo>,
        pairs: Vec<IncomingPairUi>,
        local_ips: Vec<LocalInterfaceInfo>,
        tray: Option<Tray>,
        demo: bool,
    ) -> Self {
        let selected_history_id = history_items.first().map(|item| item.id);
        Self {
            engine,
            runtime,
            config,
            snapshot,
            transfers,
            pairs,
            outbound: None,
            outbound_modal_dismissed: false,
            local_ips,
            history_items,
            selected_history_id,
            selected_full_text: None,
            selected_thumbnail: None,
            query: String::new(),
            filter: 0,
            clear_peers: false,
            tab: 0,
            pairs_menu_open: false,
            health_popover_open: false,
            toasts: Vec::new(),
            copied_key: None,
            profile_test_results: HashMap::new(),
            testing_profile_id: None,
            busy: false,
            demo,
            quitting: false,
            tray,
            window: None,
            opening_window: false,
            form: None,
            confirmation: None,
            pair_address_draft: String::new(),
            pair_pin_draft: String::new(),
            preview_epoch: 0,
            job_task: None,
        }
    }

    pub fn notify_window(entity: &Entity<Self>, cx: &mut App) {
        if let Some(handle) = entity.read(cx).window {
            let _ = handle.update(cx, |_, _, cx| cx.notify());
        }
    }

    pub fn current_palette(entity: &Entity<Self>, cx: &mut App) -> Palette {
        let (handle, theme) = {
            let d = entity.read(cx);
            (d.window, d.config.ui.theme)
        };
        let appearance = handle
            .and_then(|h| h.update(cx, |_, window, _| window.appearance()).ok())
            .unwrap_or(gpui::WindowAppearance::Dark);
        Palette::resolve(theme, appearance)
    }

    pub fn push_toast(
        entity: &Entity<Self>,
        level: ToastLevel,
        title: impl Into<String>,
        message: impl Into<String>,
        open_pairs: bool,
        duration: Duration,
        cx: &mut App,
    ) {
        let id = Uuid::new_v4();
        let title = title.into();
        let message = message.into();
        let has_window = entity.update(cx, |d, _| {
            if d.window.is_none() {
                return false;
            }
            if d.toasts.len() >= 4 {
                let drop_count = d.toasts.len() - 3;
                d.toasts.drain(0..drop_count);
            }
            d.toasts.push(ToastItem {
                id,
                level,
                title,
                message,
                open_pairs,
            });
            true
        });
        if !has_window {
            return;
        }
        Desktop::notify_window(entity, cx);
        let weak = entity.downgrade();
        cx.spawn(async move |cx| {
            cx.background_executor().timer(duration).await;
            let _ = cx.update(|cx| {
                if let Some(entity) = weak.upgrade() {
                    let removed = entity.update(cx, |d, _| {
                        let before = d.toasts.len();
                        d.toasts.retain(|t| t.id != id);
                        d.toasts.len() != before
                    });
                    if removed {
                        Desktop::notify_window(&entity, cx);
                    }
                }
            });
        })
        .detach();
    }

    pub fn flash_copied(entity: &Entity<Self>, key: impl Into<String>, cx: &mut App) {
        let key = key.into();
        let expected = key.clone();
        entity.update(cx, |d, _| d.copied_key = Some(key));
        Desktop::notify_window(entity, cx);
        let weak = entity.downgrade();
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1500))
                .await;
            let _ = cx.update(|cx| {
                if let Some(entity) = weak.upgrade() {
                    let cleared = entity.update(cx, |d, _| {
                        if d.copied_key.as_deref() == Some(expected.as_str()) {
                            d.copied_key = None;
                            true
                        } else {
                            false
                        }
                    });
                    if cleared {
                        Desktop::notify_window(&entity, cx);
                    }
                }
            });
        })
        .detach();
    }

    pub fn refresh_tray(&mut self) {
        if let Some(tray) = &mut self.tray {
            tray.refresh(&self.snapshot);
        }
    }

    pub fn show_window(entity: &Entity<Self>, tab: Option<usize>, cx: &mut App) {
        let (should_open, existing, quitting) = {
            let state = entity.read(cx);
            (
                state.window.is_none() && !state.opening_window,
                state.window,
                state.quitting,
            )
        };
        if quitting {
            return;
        }
        if let Some(tab) = tab {
            entity.update(cx, |state, _| state.tab = tab);
        }
        if should_open {
            entity.update(cx, |state, _| state.opening_window = true);
            let bounds = Bounds::centered(None, size(px(1140.), px(760.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(900.), px(600.))),
                app_id: Some(profile::APP_ID.into()),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some(profile::APP_NAME.into()),
                    ..Default::default()
                }),
                focus: true,
                show: true,
                ..Default::default()
            };
            let desktop_for_view = entity.clone();
            let desktop_for_close = entity.clone();
            let task = cx.open_window(options, move |window, cx| {
                let state = desktop_for_view.clone();
                window.on_window_should_close(cx, move |_window, cx| {
                    let keep_in_tray = desktop_for_close.read(cx).should_hide_to_tray();
                    if keep_in_tray {
                        desktop_for_close.update(cx, |d, cx| {
                            d.release_window(cx);
                        });
                        true
                    } else {
                        desktop_for_close.update(cx, |d, cx| {
                            d.quitting = true;
                            cx.quit();
                        });
                        true
                    }
                });
                cx.new(|cx| MainView::new(state, window, cx))
            });
            let weak = entity.downgrade();
            cx.spawn(async move |cx| {
                let result = task.await;
                let _ = cx.update(|cx| {
                    let Some(entity) = weak.upgrade() else {
                        return;
                    };
                    match result {
                        Ok(handle) => {
                            entity.update(cx, |d, _| {
                                d.opening_window = false;
                                d.window = Some(handle);
                            });
                            Desktop::reload(&entity, cx);
                            Desktop::load_selected_preview(&entity, cx);
                        }
                        Err(error) => {
                            eprintln!("Failed to open {} window: {error}", profile::APP_NAME);
                            let no_tray = entity.update(cx, |d, _| {
                                d.opening_window = false;
                                d.tray.is_none()
                            });
                            if no_tray {
                                cx.quit();
                            }
                        }
                    }
                });
            })
            .detach();
        } else if let Some(handle) = existing {
            let _ = handle.update(cx, |_, window, cx| {
                window.activate_window();
                cx.notify();
            });
            cx.activate(true);
        }
    }

    fn should_hide_to_tray(&self) -> bool {
        !self.quitting && self.config.ui.minimize_to_tray && self.tray.is_some()
    }

    fn release_window(&mut self, _cx: &mut Context<Self>) {
        // Drop the window handle, projected history, cached thumbnail, full text buffer,
        // popovers, and form state so background tray RAM stays minimal.
        self.window = None;
        self.history_items = Arc::from([]);
        self.selected_thumbnail = None;
        self.selected_full_text = None;
        self.form = None;
        self.confirmation = None;
        self.pairs_menu_open = false;
        self.health_popover_open = false;
        self.toasts.clear();
        self.copied_key = None;
        self.testing_profile_id = None;
    }

    pub fn reload(entity: &Entity<Self>, cx: &mut App) {
        let engine = entity.read(cx).engine.clone();
        let read_history = entity.read(cx).window.is_some();
        let runtime = entity.read(cx).runtime.clone();
        let weak = entity.downgrade();
        let (tx, rx) = async_channel::bounded(1);
        runtime.spawn(async move {
            let snapshot = engine.snapshot().await;
            let config = engine.get_config().await;
            let transfers = engine.list_transfers().await;
            let pairs = engine.list_incoming_pairs().await;
            let ips = engine.list_local_ips();
            let history = if read_history {
                Some(history::project(engine.get_history().await))
            } else {
                None
            };
            let _ = tx
                .send((snapshot, config, transfers, pairs, ips, history))
                .await;
        });
        cx.spawn(async move |cx| {
            if let Ok((snapshot, config, transfers, pairs, ips, history)) = rx.recv().await {
                let _ = cx.update(|cx| {
                    let Some(entity) = weak.upgrade() else {
                        return;
                    };
                    let mut load_preview = false;
                    entity.update(cx, |d, _| {
                        d.snapshot = snapshot;
                        d.config = config;
                        d.transfers = transfers;
                        d.pairs = pairs;
                        d.local_ips = ips;
                        if let Some(items) = history {
                            d.history_items = items;
                            d.reconcile_selection();
                            load_preview = true;
                        }
                        d.refresh_tray();
                    });
                    if load_preview {
                        Desktop::load_selected_preview(&entity, cx);
                    }
                    Desktop::notify_window(&entity, cx);
                });
            }
        })
        .detach();
    }

    pub fn handle_engine_event(entity: &Entity<Self>, event: EngineEvent, cx: &mut App) {
        let mut need_preview = false;
        let mut need_reload = false;
        let mut notify_toast: Option<(String, String)> = None;
        let mut ui_toast: Option<(ToastLevel, String, String, bool, Duration)> = None;

        entity.update(cx, |d, _| match event {
            EngineEvent::Snapshot(snapshot) => {
                d.snapshot = *snapshot;
                d.refresh_tray();
            }
            EngineEvent::HistoryUpdated(history) => {
                if d.window.is_some() {
                    let prev_id = d.selected_history_id;
                    d.history_items = history::project(history);
                    d.reconcile_selection();
                    if d.selected_history_id != prev_id
                        || d.selected_history_id.is_some_and(|id| {
                            d.selected_full_text.as_ref().map(|(fid, _)| *fid) != Some(id)
                        })
                    {
                        need_preview = true;
                    }
                }
            }
            EngineEvent::TransfersUpdated(transfers) => {
                d.transfers = transfers;
            }
            EngineEvent::IncomingPairsUpdated(pairs) => {
                d.pairs = pairs;
            }
            EngineEvent::OutboundPairUpdated(pair) => match pair.state {
                OutboundPairState::Completed => {
                    let target = pair.target_name;
                    d.outbound = None;
                    d.outbound_modal_dismissed = false;
                    need_reload = true;
                    ui_toast = Some((
                        ToastLevel::Success,
                        "Device Paired".into(),
                        format!("{target} added to trusted peers"),
                        false,
                        Duration::from_millis(4500),
                    ));
                }
                OutboundPairState::Cancelled => {
                    d.outbound = None;
                    d.outbound_modal_dismissed = false;
                }
                _ => {
                    d.outbound_modal_dismissed = false;
                    d.outbound = Some(pair);
                }
            },
            EngineEvent::Toast {
                level,
                title,
                message,
                from_remote,
            } => {
                if d.window.is_some() {
                    let toast_level = match level.as_str() {
                        "success" => ToastLevel::Success,
                        "error" => ToastLevel::Error,
                        _ => ToastLevel::Info,
                    };
                    let is_pair = title == "Pairing Request";
                    let dur = if is_pair {
                        Duration::from_secs(8)
                    } else {
                        Duration::from_millis(4500)
                    };
                    ui_toast = Some((toast_level, title.clone(), message.clone(), is_pair, dur));
                }
                if from_remote && !d.demo && d.window.is_none() && d.config.ui.notifications_enabled
                {
                    notify_toast = Some((title, message));
                }
            }
        });

        if let Some((title, message)) = notify_toast {
            entity.read(cx).runtime.spawn_blocking(move || {
                crate::platform::notify(&title, &message);
            });
        }
        if let Some((level, title, message, open_pairs, dur)) = ui_toast {
            Desktop::push_toast(entity, level, title, message, open_pairs, dur, cx);
        }
        if need_reload {
            Desktop::reload(entity, cx);
        }
        if need_preview {
            Desktop::load_selected_preview(entity, cx);
        }
        Desktop::notify_window(entity, cx);
    }

    pub fn handle_tray_action(entity: &Entity<Self>, action: TrayAction, cx: &mut App) {
        match action {
            TrayAction::Open => Desktop::show_window(entity, None, cx),
            TrayAction::Pairs => {
                entity.update(cx, |d, _| d.pairs_menu_open = true);
                Desktop::show_window(entity, Some(1), cx);
            }
            TrayAction::Toggle => {
                let next = if entity.read(cx).snapshot.sync_direction == SyncDirection::Paused {
                    SyncDirection::Bidirectional
                } else {
                    SyncDirection::Paused
                };
                Desktop::execute(entity, Job::Direction(next), false, cx);
            }
            TrayAction::Direction(direction) => {
                Desktop::execute(entity, Job::Direction(direction), false, cx);
            }
            TrayAction::Quit => {
                entity.update(cx, |d, _| d.quitting = true);
                cx.quit();
            }
        }
    }

    pub fn reconcile_selection(&mut self) {
        let filtered = history::filter_items(&self.history_items, &self.query, self.filter);
        let still_present = self
            .selected_history_id
            .is_some_and(|id| filtered.iter().any(|&idx| self.history_items[idx].id == id));
        if !still_present {
            self.selected_history_id = filtered.first().map(|&idx| self.history_items[idx].id);
            self.selected_thumbnail = None;
            self.selected_full_text = None;
        }
    }

    pub fn load_selected_preview(entity: &Entity<Self>, cx: &mut App) {
        let (epoch, id, thumb, engine, runtime) = {
            let mut result = None;
            entity.update(cx, |d, _| {
                d.preview_epoch = d.preview_epoch.wrapping_add(1);
                let Some(id) = d.selected_history_id else {
                    d.selected_thumbnail = None;
                    d.selected_full_text = None;
                    return;
                };
                let thumb = d
                    .history_items
                    .iter()
                    .find(|item| item.id == id)
                    .and_then(|item| item.thumbnail.clone());
                result = Some((
                    d.preview_epoch,
                    id,
                    thumb,
                    d.engine.clone(),
                    d.runtime.clone(),
                ));
            });
            match result {
                Some(r) => r,
                None => return,
            }
        };
        let weak = entity.downgrade();
        let (tx, rx) = async_channel::bounded(1);
        runtime.spawn(async move {
            let image = if let Some(data) = thumb {
                tokio::task::spawn_blocking(move || history::decode_thumbnail(&data))
                    .await
                    .ok()
                    .flatten()
            } else {
                None
            };
            let full_text = engine.get_history_inline_text(id).await;
            let _ = tx.send((id, image, full_text)).await;
        });
        cx.spawn(async move |cx| {
            if let Ok((id, image, full_text)) = rx.recv().await {
                let _ = cx.update(|cx| {
                    let Some(entity) = weak.upgrade() else {
                        return;
                    };
                    let updated = entity.update(cx, |d, _| {
                        if d.window.is_none()
                            || d.preview_epoch != epoch
                            || d.selected_history_id != Some(id)
                        {
                            return false;
                        }
                        d.selected_thumbnail = image.map(|img| (id, img));
                        d.selected_full_text = full_text.map(|text| (id, text));
                        true
                    });
                    if updated {
                        Desktop::notify_window(&entity, cx);
                    }
                });
            }
        })
        .detach();
    }

    pub fn refresh_ips(entity: &Entity<Self>, cx: &mut App) {
        let engine = entity.read(cx).engine.clone();
        let runtime = entity.read(cx).runtime.clone();
        let weak = entity.downgrade();
        let (tx, rx) = async_channel::bounded(1);
        runtime.spawn_blocking(move || {
            let _ = tx.send_blocking(engine.list_local_ips());
        });
        cx.spawn(async move |cx| {
            if let Ok(ips) = rx.recv().await {
                let _ = cx.update(|cx| {
                    if let Some(entity) = weak.upgrade() {
                        entity.update(cx, |d, _| d.local_ips = ips);
                        Desktop::notify_window(&entity, cx);
                    }
                });
            }
        })
        .detach();
    }

    pub fn execute(entity: &Entity<Self>, job: Job, close_dialog: bool, cx: &mut App) {
        let (can_run, engine, runtime) = {
            let d = entity.read(cx);
            (
                !d.demo && !d.busy && !d.quitting,
                d.engine.clone(),
                d.runtime.clone(),
            )
        };
        if !can_run {
            return;
        }
        entity.update(cx, |d, _| d.busy = true);
        Desktop::notify_window(entity, cx);

        let weak = entity.downgrade();
        let (tx, rx) = async_channel::bounded(1);
        let handle = runtime.spawn(async move {
            let outcome = jobs::run(&engine, job).await;
            let config = engine.get_config().await;
            let snapshot = engine.snapshot().await;
            let _ = tx.send((outcome, config, snapshot)).await;
        });
        entity.update(cx, |d, _| d.job_task = Some(handle));

        cx.spawn(async move |cx| {
            if let Ok((outcome, config, snapshot)) = rx.recv().await {
                let _ = cx.update(|cx| {
                    let Some(entity) = weak.upgrade() else {
                        return;
                    };
                    Desktop::complete(&entity, outcome, config, snapshot, close_dialog, cx);
                });
            }
        })
        .detach();
    }

    fn complete(
        entity: &Entity<Self>,
        outcome: Result<Outcome, String>,
        config: AppConfig,
        snapshot: TelemetrySnapshot,
        close_dialog: bool,
        cx: &mut App,
    ) {
        let palette = Palette::resolve(
            config.ui.theme,
            entity
                .read(cx)
                .window
                .and_then(|h| h.update(cx, |_, window, _| window.appearance()).ok())
                .unwrap_or(gpui::WindowAppearance::Dark),
        );

        let mut qr_modal: Option<FormState> = None;
        let mut edit_field: Option<(String, String)> = None;

        match &outcome {
            Ok(Outcome::QrModal(uri)) => {
                let qr = history::qr_image(uri).ok();
                qr_modal = Some(forms::qr_modal(uri, qr, palette, cx));
            }
            Ok(Outcome::EditField(key, value)) => {
                edit_field = Some((key.clone(), value.clone()));
            }
            _ => {}
        }

        let mut toast_to_push: Option<(ToastLevel, String, String)> = None;

        entity.update(cx, |d, cx| {
            d.config = config;
            d.snapshot = snapshot;
            d.busy = false;
            d.job_task = None;
            d.testing_profile_id = None;
            d.refresh_tray();

            match outcome {
                Err(error) => {
                    if let Some(form) = &mut d.form {
                        form.note = error.clone();
                    }
                    toast_to_push = Some((ToastLevel::Error, "Action Failed".into(), error));
                }
                Ok(Outcome::Message(message)) => {
                    if close_dialog {
                        d.form = None;
                        d.confirmation = None;
                    }
                    if !message.is_empty() {
                        if let Some(form) = &mut d.form {
                            form.note = message.clone();
                        }
                        toast_to_push = Some((ToastLevel::Success, "Done".into(), message));
                    }
                }
                Ok(Outcome::EditField(_, _)) => {
                    if let (Some((key, value)), Some(form)) = (edit_field, d.form.as_mut()) {
                        form.set_text_value(&key, &value, cx);
                    }
                }
                Ok(Outcome::Pair(pair)) => {
                    d.pair_pin_draft.clear();
                    d.outbound_modal_dismissed = false;
                    d.outbound = Some(pair);
                }
                Ok(Outcome::ConnectionTest(result)) => {
                    if let Some(form) = &mut d.form {
                        let extra = result
                            .detected_cert_fingerprint
                            .as_ref()
                            .map_or(String::new(), |fp| {
                                format!(" · Detected TLS fingerprint: {fp}")
                            });
                        form.note = format!("{}{}", result.message, extra);
                        form.detected_fingerprint = result.detected_cert_fingerprint;
                    }
                }
                Ok(Outcome::ProfileTest(id, result)) => {
                    d.profile_test_results.insert(id, result);
                }
                Ok(Outcome::QrModal(_)) => {
                    d.form = qr_modal;
                }
            }
        });

        if let Some((level, title, message)) = toast_to_push {
            Desktop::push_toast(
                entity,
                level,
                title,
                message,
                false,
                Duration::from_millis(3500),
                cx,
            );
        }
        Desktop::notify_window(entity, cx);
    }

    pub fn submit_form(entity: &Entity<Self>, cx: &mut App) {
        let palette = Desktop::current_palette(entity, cx);
        let next: Result<Option<(Job, bool)>, String> = {
            let d = entity.read(cx);
            let Some(form) = &d.form else {
                return;
            };
            match form.kind {
                FormKind::Confirm => Ok(d.confirmation.clone().map(|job| (job, true))),
                FormKind::Settings(section) => form
                    .update_settings(d.config.clone(), section, cx)
                    .map(|config| Some((Job::Settings(section, Box::new(config)), true))),
                FormKind::Lan => form.lan(cx).map(|lan| Some((Job::Lan(lan), true))),
                FormKind::Hub => form.hub(cx).map(|hub| Some((Job::Hub(hub), true))),
                FormKind::Profile { .. } => form
                    .profile(cx)
                    .map(|profile| Some((Job::SaveProfile(profile), true))),
                FormKind::Peer(peer_id) => {
                    let (muted, direction) = form.peer_settings(cx);
                    Ok(Some((Job::PeerSettings(peer_id, muted, direction), true)))
                }
                FormKind::Import => {
                    let uri = form.value("uri", cx);
                    if uri.trim().is_empty() {
                        Err("Paste an invite URI first".into())
                    } else {
                        Ok(Some((Job::Import(uri), true)))
                    }
                }
                FormKind::QrModal => {
                    let import_uri = form.value("import_uri", cx);
                    if !import_uri.trim().is_empty() {
                        Ok(Some((Job::Import(import_uri), true)))
                    } else {
                        Ok(Some((Job::CopyText(form.value("share_uri", cx)), true)))
                    }
                }
                FormKind::ChooseProfile => {
                    let selected = form.value("mode", cx);
                    let mode = forms::PROFILE_TYPES
                        .iter()
                        .position(|label| *label == selected)
                        .unwrap_or(0);
                    let generated = d.engine.generate_new_room_code();
                    let next_form = forms::profile(None, mode, &generated, palette, cx);
                    entity.update(cx, |d, _| d.form = Some(next_form));
                    Desktop::notify_window(entity, cx);
                    return;
                }
            }
        };
        match next {
            Err(error) => {
                entity.update(cx, |d, _| {
                    if let Some(form) = &mut d.form {
                        form.note = error.clone();
                    }
                });
                Desktop::push_toast(
                    entity,
                    ToastLevel::Error,
                    "Validation",
                    error,
                    false,
                    Duration::from_secs(4),
                    cx,
                );
            }
            Ok(Some((job, close))) => Desktop::execute(entity, job, close, cx),
            Ok(None) => {}
        }
    }
}

pub struct MainView {
    pub(crate) desktop: Entity<Desktop>,
    focus_handle: FocusHandle,
    pub(crate) search_input: Entity<TextInput>,
    pub(crate) pair_address_input: Entity<TextInput>,
    pub(crate) pair_pin_input: Entity<TextInput>,
    pub(crate) history_scroll: UniformListScrollHandle,
    pub(crate) preview_scroll: ScrollHandle,
    pub(crate) content_scroll: ScrollHandle,
    pub(crate) modal_scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl Focusable for MainView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl MainView {
    fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let palette = Palette::resolve(desktop.read(cx).config.ui.theme, window.appearance());
        let (initial_query, initial_addr, initial_pin) = {
            let d = desktop.read(cx);
            (
                d.query.clone(),
                d.pair_address_draft.clone(),
                d.pair_pin_draft.clone(),
            )
        };
        let search_input = cx.new(|cx| {
            TextInput::new(
                cx,
                "Search clipboard history...",
                initial_query,
                false,
                palette,
            )
        });
        let pair_address_input = cx.new(|cx| {
            TextInput::new(
                cx,
                "Manual IP:Port (e.g. 192.168.1.50:48215)",
                initial_addr,
                false,
                palette,
            )
        });
        let pair_pin_input = cx.new(|cx| TextInput::new(cx, "000000", initial_pin, false, palette));

        let desktop_search = desktop.clone();
        let sub_search = cx.subscribe(&search_input, move |this, _, event, cx| {
            if let TextInputEvent::Changed(value) = event {
                desktop_search.update(cx, |d, _| {
                    d.query = value.clone();
                    d.reconcile_selection();
                });
                this.history_scroll
                    .scroll_to_item(0, gpui::ScrollStrategy::Top);
                Desktop::load_selected_preview(&desktop_search, cx);
                cx.notify();
            }
        });

        let desktop_addr = desktop.clone();
        let sub_addr = cx.subscribe(&pair_address_input, move |_, _, event, cx| match event {
            TextInputEvent::Changed(value) => {
                desktop_addr.update(cx, |d, _| d.pair_address_draft = value.clone());
            }
            TextInputEvent::Submitted(value) => {
                let addr = value.trim().to_owned();
                if addr.is_empty() {
                    Desktop::push_toast(
                        &desktop_addr,
                        ToastLevel::Error,
                        "Pairing",
                        "Enter a pairing address",
                        false,
                        Duration::from_secs(4),
                        cx,
                    );
                } else {
                    Desktop::execute(&desktop_addr, Job::Pair(addr), false, cx);
                }
            }
        });

        let desktop_pin = desktop.clone();
        let sub_pin = cx.subscribe(&pair_pin_input, move |_, _, event, cx| match event {
            TextInputEvent::Changed(value) => {
                desktop_pin.update(cx, |d, _| d.pair_pin_draft = value.clone());
            }
            TextInputEvent::Submitted(value) => {
                let pin = value.trim().to_owned();
                let session = desktop_pin.read(cx).outbound.as_ref().map(|p| p.session_id);
                if let Some(session_id) = session {
                    if !pin.is_empty() {
                        Desktop::execute(&desktop_pin, Job::VerifyPin(session_id, pin), false, cx);
                    }
                }
            }
        });

        Self {
            desktop,
            focus_handle: cx.focus_handle(),
            search_input,
            pair_address_input,
            pair_pin_input,
            history_scroll: UniformListScrollHandle::new(),
            preview_scroll: ScrollHandle::new(),
            content_scroll: ScrollHandle::new(),
            modal_scroll: ScrollHandle::new(),
            _subscriptions: vec![sub_search, sub_addr, sub_pin],
        }
    }

    fn sync_input_palettes(&self, p: Palette, busy: bool, demo: bool, cx: &mut App) {
        self.search_input
            .update(cx, |input, _| input.set_palette(p));
        self.pair_address_input.update(cx, |input, cx| {
            input.set_palette(p);
            input.set_disabled(busy || demo, cx);
        });
        self.pair_pin_input.update(cx, |input, cx| {
            input.set_palette(p);
            input.set_disabled(busy || demo, cx);
        });
        let form_inputs: Vec<Entity<TextInput>> = self
            .desktop
            .read(cx)
            .form
            .as_ref()
            .map(|form| {
                form.fields
                    .iter()
                    .filter_map(|field| match &field.widget {
                        FieldWidget::Text { input, .. } => Some(input.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        for input in form_inputs {
            input.update(cx, |input, _| input.set_palette(p));
        }
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (theme_mode, tab, busy, demo) = {
            let d = self.desktop.read(cx);
            (d.config.ui.theme, d.tab, d.busy, d.demo)
        };
        let p = Palette::resolve(theme_mode, window.appearance());
        self.sync_input_palettes(p, busy, demo, cx);

        let body = match tab {
            1 => views::devices::render_devices_view(self, p, cx),
            2 => views::connections::render_connections_view(self, p, cx),
            3 => views::settings::render_settings_view(self, p, cx),
            _ => views::clipboard::render_clipboard_view(self, p, cx),
        };
        let pairs_popover = views::overlays::render_pairs_popover(self, p, cx);
        let health_popover = views::overlays::render_health_popover(self, p, cx);
        let outbound_modal = views::overlays::render_outbound_pair_modal(self, p, cx);
        let form_modal = views::overlays::render_form_modal(self, p, cx);
        let toast_stack = views::overlays::render_toast_stack(self, p, cx);

        let desktop_drop = self.desktop.clone();
        let desktop_esc = self.desktop.clone();

        div()
            .id("root")
            .track_focus(&self.focus_handle)
            .on_action(move |_: &CloseDialog, _, cx| {
                desktop_esc.update(cx, |d, _| {
                    d.form = None;
                    d.confirmation = None;
                    d.pairs_menu_open = false;
                    d.health_popover_open = false;
                    if d.outbound
                        .as_ref()
                        .is_some_and(|o| o.state == OutboundPairState::Failed)
                    {
                        d.outbound_modal_dismissed = true;
                        d.outbound = None;
                    }
                });
                Desktop::notify_window(&desktop_esc, cx);
            })
            .drag_over::<ExternalPaths>(move |style, _, _, _| {
                style.border_2().border_color(p.accent)
            })
            .on_drop::<ExternalPaths>(move |paths, _, cx| {
                let files: Vec<std::path::PathBuf> = paths.paths().iter().cloned().collect();
                if !files.is_empty() {
                    Desktop::execute(&desktop_drop, Job::SendFiles(files), false, cx);
                }
            })
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.bg)
            .text_color(p.text)
            .child(views::shell::render_telemetry_bar(self, p, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(views::shell::render_sidebar(self, p, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .p_5()
                            .child(body),
                    ),
            )
            .when_some(pairs_popover, |this, pop| this.child(pop))
            .when_some(health_popover, |this, pop| this.child(pop))
            .when_some(outbound_modal, |this, modal| this.child(modal))
            .when_some(form_modal, |this, modal| this.child(modal))
            .when_some(toast_stack, |this, stack| this.child(stack))
    }
}

pub fn run(
    runtime: tokio::runtime::Runtime,
    engine: Arc<SyncEngine>,
    instance: Instance,
    demo: bool,
    minimized: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut events = engine.subscribe();
    let (config, snapshot, history_items, transfers, pairs) = runtime.block_on(async {
        let config = engine.get_config().await;
        let snapshot = engine.snapshot().await;
        let history = history::project(engine.get_history().await);
        let transfers = engine.list_transfers().await;
        let pairs = engine.list_incoming_pairs().await;
        (config, snapshot, history, transfers, pairs)
    });
    let local_ips = engine.list_local_ips();
    let start_hidden = minimized || config.ui.start_minimized;
    let signal_path = instance.signal.clone();
    let runtime_handle = runtime.handle().clone();

    let (event_tx, event_rx) = async_channel::unbounded::<Option<EngineEvent>>();
    let event_pump = runtime.spawn(async move {
        loop {
            match events.recv().await {
                Ok(event) => {
                    if event_tx.send(Some(event)).await.is_err() {
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => {
                    if event_tx.send(None).await.is_err() {
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    let (tray_tx, tray_rx) = async_channel::unbounded::<TrayAction>();
    let engine_for_app = engine.clone();

    let application = gpui_platform::application()
        .with_assets(crate::icons::IconAssets)
        .with_quit_mode(QuitMode::Explicit);
    application.run(move |cx: &mut App| {
        crate::input::register_keybindings(cx);
        register_keybindings(cx);

        let tray = if !demo || start_hidden {
            match Tray::new(tray_tx.clone()) {
                Ok(mut tray) => {
                    tray.refresh(&snapshot);
                    Some(tray)
                }
                Err(error) => {
                    eprintln!("{} tray unavailable: {error}", profile::APP_NAME);
                    None
                }
            }
        } else {
            None
        };

        if !demo && config.ui.autostart {
            runtime_handle.spawn_blocking(|| {
                if let Err(error) = crate::platform::set_autostart(true) {
                    eprintln!("{} autostart refresh failed: {error}", profile::APP_NAME);
                }
            });
        }

        let has_tray = tray.is_some();
        let desktop = cx.new(|_| {
            Desktop::new(
                engine_for_app.clone(),
                runtime_handle.clone(),
                config,
                snapshot,
                history_items,
                transfers,
                pairs,
                local_ips,
                tray,
                demo,
            )
        });
        cx.set_global(DesktopState(desktop));
        let desktop = cx.global::<DesktopState>().0.clone();

        let weak_events = desktop.downgrade();
        cx.spawn(async move |cx| {
            while let Ok(event) = event_rx.recv().await {
                let _ = cx.update(|cx| {
                    if let Some(entity) = weak_events.upgrade() {
                        match event {
                            Some(event) => Desktop::handle_engine_event(&entity, event, cx),
                            None => Desktop::reload(&entity, cx),
                        }
                    }
                });
            }
        })
        .detach();

        let weak_tray = desktop.downgrade();
        cx.spawn(async move |cx| {
            while let Ok(action) = tray_rx.recv().await {
                let _ = cx.update(|cx| {
                    if let Some(entity) = weak_tray.upgrade() {
                        Desktop::handle_tray_action(&entity, action, cx);
                    }
                });
            }
        })
        .detach();

        let weak_timer = desktop.downgrade();
        let sig = signal_path.clone();
        cx.spawn(async move |cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let activated = std::fs::remove_file(&sig).is_ok();
            let _ = cx.update(|cx| {
                let Some(entity) = weak_timer.upgrade() else {
                    return;
                };
                if activated {
                    Desktop::show_window(&entity, None, cx);
                }
                let should_tick = {
                    let d = entity.read(cx);
                    d.window.is_some()
                        && (d.pairs_menu_open
                            || (!d.pairs.is_empty() && d.tab == 1)
                            || d.outbound.is_some())
                };
                if should_tick {
                    Desktop::notify_window(&entity, cx);
                }
            });
        })
        .detach();

        if !start_hidden || !has_tray {
            Desktop::show_window(&desktop, None, cx);
        }
    });

    event_pump.abort();
    runtime.block_on(engine.shutdown());
    drop(instance);
    Ok(())
}
