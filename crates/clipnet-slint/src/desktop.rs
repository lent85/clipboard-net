use crate::{
    forms::{self, Form, FormKind},
    history::{self, Item},
    jobs::{self, Job, Outcome},
    platform::{Instance, Tray, TrayAction},
    view, HistoryWindow,
};
use clipnet_core::{
    config::{AppConfig, SyncDirection},
    engine::{EngineEvent, SyncEngine, TelemetrySnapshot},
    transfer::TransferInfo,
    transport::{
        p2p_server::{IncomingPairUi, PairResponseAction},
        OutboundPairInfo,
    },
};
use slint::{
    winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor},
    CloseRequestResponse, ComponentHandle, Timer, TimerMode,
};
use std::{cell::RefCell, error::Error, path::PathBuf, sync::Arc, time::Duration};
use tokio::{
    runtime::{Handle, Runtime},
    sync::{broadcast, watch},
};
use uuid::Uuid;

thread_local! {
    static APP: RefCell<Option<Desktop>> = const { RefCell::new(None) };
}

struct Window {
    ui: HistoryWindow,
    history: watch::Sender<Arc<[Item]>>,
}

struct Desktop {
    engine: Arc<SyncEngine>,
    runtime: Handle,
    config: AppConfig,
    snapshot: TelemetrySnapshot,
    window: Option<Window>,
    tray: Option<Tray>,
    form: Option<Form>,
    confirmation: Option<Job>,
    transfers: Vec<TransferInfo>,
    pairs: Vec<IncomingPairUi>,
    outbound: Option<OutboundPairInfo>,
    ips: String,
    tab: i32,
    visible: bool,
    focused: bool,
    hidden_epoch: u64,
    window_epoch: u64,
    busy: bool,
    job: Option<tokio::task::JoinHandle<()>>,
    demo: bool,
    quitting: bool,
}

pub fn run(
    runtime: &Runtime,
    engine: Arc<SyncEngine>,
    instance: &Instance,
    demo: bool,
    minimized: bool,
) -> Result<(), Box<dyn Error>> {
    let mut events = engine.subscribe();
    let (config, snapshot) =
        runtime.block_on(async { (engine.get_config().await, engine.snapshot().await) });
    let start_hidden = minimized || config.ui.start_minimized;
    let desktop = Desktop {
        engine,
        runtime: runtime.handle().clone(),
        config,
        snapshot,
        window: None,
        tray: None,
        form: None,
        confirmation: None,
        transfers: Vec::new(),
        pairs: Vec::new(),
        outbound: None,
        ips: String::new(),
        tab: 0,
        visible: false,
        focused: false,
        hidden_epoch: 0,
        window_epoch: 0,
        busy: false,
        job: None,
        demo,
        quitting: false,
    };
    APP.with(|app| *app.borrow_mut() = Some(desktop));
    slint::invoke_from_event_loop(move || {
        with_app(|app| {
            if !demo || start_hidden {
                match Tray::new(tray_action) {
                    Ok(mut tray) => {
                        tray.refresh(&app.snapshot);
                        app.tray = Some(tray);
                    }
                    Err(error) => eprintln!("ClipboardNet tray unavailable: {error}"),
                }
                if !demo && app.config.ui.autostart {
                    app.runtime.spawn_blocking(|| {
                        if let Err(error) = crate::platform::set_autostart(true) {
                            eprintln!(
                                "ClipboardNet could not refresh autostart registration: {error}"
                            );
                        }
                    });
                }
            }
            if !start_hidden || app.tray.is_none() {
                app.show(None);
            }
        })
    })?;
    let signal = instance.signal.clone();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        if std::fs::remove_file(&signal).is_ok() {
            with_app(|app| app.show(None));
        }
        with_app(|app| app.tick());
    });
    let bridge = slint::spawn_local(async move {
        loop {
            match events.recv().await {
                Ok(event) => with_app(|app| app.event(event)),
                Err(broadcast::error::RecvError::Lagged(_)) => with_app(Desktop::reload),
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    })?;
    let result = slint::run_event_loop_until_quit();
    timer.stop();
    bridge.abort();
    let job = APP.with(|app| app.borrow_mut().take().and_then(|mut app| app.job.take()));
    if let Some(job) = job {
        job.abort();
        let _ = runtime.block_on(job);
    }
    result?;
    Ok(())
}

fn with_app(action: impl FnOnce(&mut Desktop)) {
    APP.with(|app| {
        if let Some(app) = app.borrow_mut().as_mut() {
            action(app);
        }
    });
}

fn tray_action(action: TrayAction) {
    with_app(|app| match action {
        TrayAction::Open => app.show(None),
        TrayAction::Pairs => app.show(Some(1)),
        TrayAction::Toggle => {
            let next = if app.snapshot.sync_direction == SyncDirection::Paused {
                SyncDirection::Bidirectional
            } else {
                SyncDirection::Paused
            };
            app.execute(Job::Direction(next), false);
        }
        TrayAction::Direction(direction) => app.execute(Job::Direction(direction), false),
        TrayAction::Quit => app.quit(),
    });
}

impl Desktop {
    fn show(&mut self, tab: Option<i32>) {
        if self.quitting {
            return;
        }
        self.hidden_epoch = self.hidden_epoch.wrapping_add(1);
        if let Some(tab) = tab {
            self.tab = tab;
        }
        if self.window.is_none() {
            match self.create_window() {
                Ok(window) => {
                    self.window_epoch = self.window_epoch.wrapping_add(1);
                    self.window = Some(window);
                    self.reload();
                }
                Err(error) => {
                    eprintln!("Failed to open ClipboardNet: {error}");
                    if self.tray.is_none() {
                        self.quit();
                    }
                    return;
                }
            }
        }
        let ui = &self.window.as_ref().expect("window created").ui;
        ui.set_tab(self.tab);
        if let Err(error) = ui.show() {
            eprintln!("Failed to show ClipboardNet: {error}");
            self.quit();
            return;
        }
        self.visible = true;
        ui.window().with_winit_window(|window| {
            window.set_minimized(false);
            window.focus_window();
        });
        self.render();
    }

    fn create_window(&self) -> Result<Window, Box<dyn Error>> {
        let ui = HistoryWindow::new()?;
        ui.set_app_name(crate::profile::APP_NAME.into());
        let (history, receiver) = watch::channel(Arc::from([]));
        history::bind(&ui, &self.runtime, self.engine.clone(), receiver)?;
        ui.set_demo(self.demo);
        ui.set_busy(self.busy);
        ui.on_act(|action, value| with_app(|app| app.action(action.as_str(), value.as_str())));
        ui.on_field_edited(|key, value| {
            with_app(|app| {
                if let Some(form) = &app.form {
                    form.edit(key.as_str(), value.as_str(), false);
                }
            })
        });
        ui.window().on_close_requested(|| {
            // Queue the close so hiding and dropping components happens outside the window callback.
            let _ = slint::invoke_from_event_loop(|| with_app(Desktop::close));
            CloseRequestResponse::KeepWindowShown
        });
        ui.window().on_winit_window_event(|_, event| {
            let action = match event {
                WindowEvent::Focused(focused) => WindowAction::Focus(*focused),
                WindowEvent::HoveredFile(_) => WindowAction::Drag(true),
                WindowEvent::HoveredFileCancelled => WindowAction::Drag(false),
                WindowEvent::DroppedFile(path) => WindowAction::Drop(path.clone()),
                _ => return EventResult::Propagate,
            };
            // winit delivers one DroppedFile per path. The next event loop tick
            // batches the paths into a single outgoing transfer.
            let _ = slint::invoke_from_event_loop(move || handle_window_action(action));
            EventResult::Propagate
        });
        Ok(Window { ui, history })
    }

    fn close(&mut self) {
        if !self.config.ui.minimize_to_tray || self.tray.is_none() {
            self.quit();
            return;
        }
        let Some(window) = &self.window else {
            return;
        };
        self.tab = window.ui.get_tab();
        let _ = window.ui.hide();
        self.visible = false;
        self.focused = false;
        self.hidden_epoch = self.hidden_epoch.wrapping_add(1);
        let epoch = self.hidden_epoch;
        Timer::single_shot(Duration::from_secs(30), move || {
            with_app(|app| {
                if !app.visible && app.hidden_epoch == epoch {
                    app.window = None;
                    app.form = None;
                    app.confirmation = None;
                }
            })
        });
    }

    fn quit(&mut self) {
        self.quitting = true;
        let _ = slint::quit_event_loop();
    }

    fn tick(&self) {
        if let Some(window) = &self.window {
            let ui = &window.ui;
            if self.visible && ui.get_tab() == 1 {
                view::select_pair(ui, &self.pairs, ui.get_pair_id().as_str());
                if let Some(outbound) = &self.outbound {
                    view::outbound(ui, outbound);
                }
            }
        }
    }

    fn reload(&mut self) {
        let epoch = self.window_epoch;
        let engine = self.engine.clone();
        let read_history = self.window.is_some();
        self.runtime.spawn(async move {
            let snapshot = engine.snapshot().await;
            let config = engine.get_config().await;
            let transfers = engine.list_transfers().await;
            let pairs = engine.list_incoming_pairs().await;
            let ips = list_ips(&engine);
            let history = if read_history {
                Some(history::project(engine.get_history().await))
            } else {
                None
            };
            let _ = slint::invoke_from_event_loop(move || {
                with_app(|app| {
                    app.snapshot = snapshot;
                    app.config = config;
                    app.transfers = transfers;
                    app.pairs = pairs;
                    app.ips = ips;
                    if app.window_epoch == epoch {
                        if let (Some(window), Some(history)) = (&app.window, history) {
                            window.history.send_replace(history);
                        }
                    }
                    if let Some(tray) = &mut app.tray {
                        tray.refresh(&app.snapshot);
                    }
                    app.render();
                })
            });
        });
    }

    fn render(&self) {
        let Some(window) = &self.window else {
            return;
        };
        let ui = &window.ui;
        view::theme(ui, self.config.ui.theme);
        view::header(ui, &self.snapshot, self.demo);
        view::incoming(ui, &self.pairs);
        match ui.get_tab() {
            0 => view::transfers(ui, &self.transfers),
            1 => {
                view::devices(ui, &self.snapshot);
                if let Some(outbound) = &self.outbound {
                    view::outbound(ui, outbound);
                }
            }
            2 => view::network(ui, &self.snapshot, &self.config, &self.ips),
            3 => view::diagnostics(ui, &self.snapshot),
            _ => {}
        }
    }

    fn event(&mut self, event: EngineEvent) {
        match event {
            EngineEvent::Snapshot(snapshot) => {
                self.snapshot = *snapshot;
                if let Some(tray) = &mut self.tray {
                    tray.refresh(&self.snapshot);
                }
                self.render();
            }
            EngineEvent::HistoryUpdated(history) => {
                if let Some(window) = &self.window {
                    window.history.send_replace(history::project(history));
                }
            }
            EngineEvent::TransfersUpdated(transfers) => {
                self.transfers = transfers;
                if let Some(window) = &self.window {
                    if window.ui.get_tab() == 0 {
                        view::transfers(&window.ui, &self.transfers);
                    }
                }
            }
            EngineEvent::IncomingPairsUpdated(pairs) => {
                self.pairs = pairs;
                if let Some(window) = &self.window {
                    view::incoming(&window.ui, &self.pairs);
                }
            }
            EngineEvent::OutboundPairUpdated(pair) => {
                if let Some(window) = &self.window {
                    view::outbound(&window.ui, &pair);
                }
                self.outbound = Some(pair);
            }
            EngineEvent::Toast {
                title,
                message,
                from_remote,
                ..
            } => {
                if self.visible {
                    self.feedback(&format!("{title} · {message}"));
                }
                if from_remote
                    && !self.demo
                    && !self.focused
                    && self.config.ui.notifications_enabled
                {
                    self.runtime
                        .spawn_blocking(move || crate::platform::notify(&title, &message));
                }
            }
        }
    }

    fn execute(&mut self, job: Job, close_dialog: bool) {
        if self.demo || self.busy || self.quitting {
            return;
        }
        self.busy = true;
        if let Some(window) = &self.window {
            window.ui.set_busy(true);
        }
        let engine = self.engine.clone();
        self.job = Some(self.runtime.spawn(async move {
            let outcome = jobs::run(&engine, job).await;
            let config = engine.get_config().await;
            let _ = slint::invoke_from_event_loop(move || {
                with_app(|app| {
                    app.config = config;
                    app.busy = false;
                    app.job = None;
                    app.complete(outcome, close_dialog);
                })
            });
        }));
    }

    fn complete(&mut self, outcome: Result<Outcome, String>, close_dialog: bool) {
        let ui = self.window.as_ref().map(|window| window.ui.clone_strong());
        if let Some(ui) = &ui {
            ui.set_busy(false);
        }
        match outcome {
            Err(error) => self.feedback(&error),
            Ok(Outcome::Message(message)) => {
                if close_dialog {
                    self.close_form();
                }
                if !message.is_empty() {
                    self.feedback(&message);
                }
            }
            Ok(Outcome::EditField(key, value)) => {
                if let Some(form) = &self.form {
                    form.edit(&key, &value, true);
                }
            }
            Ok(Outcome::Pair(pair)) => {
                if let Some(ui) = &ui {
                    ui.set_pair_pin("".into());
                    view::outbound(ui, &pair);
                }
                self.outbound = Some(pair);
            }
            Ok(Outcome::ConnectionTest(result)) => {
                if let (Some(ui), Some(form)) = (&ui, &mut self.form) {
                    let extra = result
                        .detected_cert_fingerprint
                        .as_ref()
                        .map_or(String::new(), |fp| {
                            format!(" · Detected TLS fingerprint: {fp}")
                        });
                    ui.set_dialog_note(format!("{}{}", result.message, extra).into());
                    form.detected_fingerprint = result.detected_cert_fingerprint;
                    ui.set_can_pin(form.detected_fingerprint.is_some());
                }
            }
            Ok(Outcome::SharedUri(uri)) => {
                if let Some(ui) = &ui {
                    let form = Form::open(
                        ui,
                        FormKind::Share,
                        "Share hub",
                        "Copy URI",
                        vec![forms::special(6, "uri", "Invite URI", &uri)],
                    );
                    if let Ok(image) = view::qr(&uri) {
                        ui.set_dialog_image(image);
                    }
                    self.form = Some(form);
                }
            }
            Ok(Outcome::LocalIps(ips)) => {
                if let Some(ui) = &ui {
                    if let Some(first) = ips.first() {
                        let options = ips.iter().map(String::as_str).collect::<Vec<_>>();
                        self.form = Some(Form::open(
                            ui,
                            FormKind::LocalIp,
                            "Local network address",
                            "Copy IP",
                            vec![forms::choice("ip", "IP address", first, &options)],
                        ));
                    } else {
                        self.feedback("No local addresses found");
                    }
                }
            }
        }
        self.render();
    }

    fn feedback(&self, text: &str) {
        if let Some(window) = &self.window {
            window.ui.set_feedback(text.into());
            if window.ui.get_dialog_title() != "" {
                window.ui.set_dialog_note(text.into());
            }
        }
    }

    fn close_form(&mut self) {
        if let Some(window) = &self.window {
            Form::close(&window.ui);
        }
        self.form = None;
        self.confirmation = None;
    }

    fn action(&mut self, action: &str, value: &str) {
        if let Err(error) = self.try_action(action, value) {
            self.feedback(&error);
        }
    }

    fn try_action(&mut self, action: &str, value: &str) -> Result<(), String> {
        let Some(window) = &self.window else {
            return Ok(());
        };
        let ui = window.ui.clone_strong();
        match action {
            "tab" => {
                self.tab = ui.get_tab();
                if self.tab == 2 {
                    let engine = self.engine.clone();
                    self.runtime.spawn_blocking(move || {
                        let ips = list_ips(&engine);
                        let _ = slint::invoke_from_event_loop(move || {
                            with_app(|app| {
                                app.ips = ips;
                                app.render();
                            })
                        });
                    });
                }
                self.render();
                return Ok(());
            }
            "select-transfer" => view::select_transfer(&ui, &self.transfers, value),
            "select-device" => view::select_device(&ui, &self.snapshot, value),
            "select-pair" => view::select_pair(&ui, &self.pairs, value),
            "select-profile" => view::select_profile(&ui, &self.config, value),
            _ => return self.perform_action(&ui, action, value),
        }
        Ok(())
    }

    fn perform_action(
        &mut self,
        ui: &HistoryWindow,
        action: &str,
        value: &str,
    ) -> Result<(), String> {
        if self.busy || self.demo {
            return Ok(());
        }
        let id = || Uuid::parse_str(value).map_err(|_| "Select an item first".to_owned());
        let job = match action {
            "copy" => Job::Copy(id()?),
            "resend" => Job::Resend(id()?),
            "pin" => Job::Pin(id()?),
            "delete" => Job::Delete(id()?),
            "history-folder" => Job::HistoryFolder(id()?),
            "pick-files" => Job::PickFiles,
            "approve" => Job::Approve(id()?),
            "reject-transfer" => Job::RejectTransfer(id()?),
            "cancel-transfer" => Job::CancelTransfer(id()?),
            "transfer-folder" => Job::TransferFolder(id()?),
            "direction" => Job::Direction(match value {
                "1" => SyncDirection::SendOnly,
                "2" => SyncDirection::ReceiveOnly,
                "3" => SyncDirection::Paused,
                _ => SyncDirection::Bidirectional,
            }),
            "pair" => {
                if value.trim().is_empty() {
                    return Err("Enter a pairing address".into());
                }
                Job::Pair(value.trim().to_owned())
            }
            "pair-device" => {
                let id = id()?;
                let peer = self
                    .snapshot
                    .discovered_peers
                    .iter()
                    .find(|peer| peer.device_id == id)
                    .ok_or("Device is no longer discovered")?;
                let host = peer.addrs.first().ok_or("Device has no network address")?;
                Job::Pair(if host.contains(':') {
                    format!("[{host}]:{}", peer.port)
                } else {
                    format!("{host}:{}", peer.port)
                })
            }
            "submit-pin" => {
                let session = self.outbound.as_ref().ok_or("No active pairing session")?;
                if value.trim().is_empty() {
                    return Err("Enter the PIN from the other device".into());
                }
                Job::VerifyPin(session.session_id, value.trim().to_owned())
            }
            "cancel-pair" => Job::CancelPair(id()?),
            "require-pin" => Job::PairResponse(id()?, PairResponseAction::RequirePin),
            "reject-pair" => Job::PairResponse(id()?, PairResponseAction::Reject),
            "reconnect" => Job::Reconnect(id()?),
            "ping" => Job::Ping,
            "toggle-profile" => Job::ToggleProfile(id()?),
            "share" => Job::Share,
            "local-ip" => Job::LocalIps,
            "diagnostics" => Job::Diagnostics,
            "browse" => Job::Browse {
                field: value.into(),
            },
            "test-profile" => {
                Job::TestProfile(self.form.as_ref().ok_or("No connection form")?.profile()?)
            }
            "pin-cert" => {
                if let Some(form) = &self.form {
                    if let Some(fingerprint) = &form.detected_fingerprint {
                        form.edit("fingerprint", fingerprint, true);
                        ui.set_dialog_note("Fingerprint applied to form. Save to keep it.".into());
                    }
                }
                return Ok(());
            }
            "close-dialog" => {
                self.close_form();
                return Ok(());
            }
            "dialog-aux" => {
                let Some(form) = &self.form else {
                    return Ok(());
                };
                match form.kind {
                    FormKind::Hub => Job::CopyText(form.value("secret")),
                    FormKind::Profile { mode: 2, .. } => {
                        form.edit("secret", &self.engine.generate_new_room_code(), true);
                        return Ok(());
                    }
                    _ => return Ok(()),
                }
            }
            "submit" => return self.submit(ui),
            _ => return self.open_form(ui, action, value),
        };
        self.execute(job, false);
        Ok(())
    }

    fn open_form(&mut self, ui: &HistoryWindow, action: &str, value: &str) -> Result<(), String> {
        let id = || Uuid::parse_str(value).map_err(|_| "Select an item first".to_owned());
        let (kind, title, submit, fields) = match action {
            "reset" | "clear" | "revoke" | "delete-profile" => {
                let (title, note, job) = match action {
                    "clear" if value == "true" => (
                        "Clear unpinned history?",
                        "This also clears unpinned history on connected peers.",
                        Job::Clear(true),
                    ),
                    "clear" => (
                        "Clear unpinned history?",
                        "Pinned items will be kept.",
                        Job::Clear(false),
                    ),
                    "revoke" => (
                        "Remove device trust?",
                        "The device will need to pair again.",
                        Job::Revoke(id()?),
                    ),
                    "delete-profile" => (
                        "Delete connection?",
                        "This removes the saved connection profile.",
                        Job::DeleteProfile(id()?),
                    ),
                    _ => (
                        "Reset device identity?",
                        "Trusted devices will need to pair again.",
                        Job::Reset,
                    ),
                };
                self.confirmation = Some(job);
                self.form = Some(Form::open(
                    ui,
                    FormKind::Confirm,
                    title,
                    "Confirm",
                    Vec::new(),
                ));
                ui.set_dialog_note(note.into());
                return Ok(());
            }
            "settings" => {
                let section = value.parse().map_err(|_| "Select a settings section")?;
                let (title, fields) = forms::settings(&self.config, section);
                (FormKind::Settings(section), title, "Save", fields)
            }
            "peer-settings" => {
                let peer_id = id()?;
                let peer = self
                    .snapshot
                    .trusted_peers
                    .iter()
                    .find(|peer| peer.device_id == peer_id)
                    .ok_or("Device is no longer paired")?;
                let direction = match peer.direction_override {
                    None => 0,
                    Some(SyncDirection::Bidirectional) => 1,
                    Some(SyncDirection::SendOnly) => 2,
                    Some(SyncDirection::ReceiveOnly) => 3,
                    Some(SyncDirection::Paused) => 4,
                };
                (
                    FormKind::Peer(peer_id),
                    "Device sync settings",
                    "Save",
                    vec![
                        forms::check("muted", "Mute device", peer.muted),
                        forms::choice(
                            "direction",
                            "Sync direction",
                            forms::DIRECTIONS[direction],
                            &forms::DIRECTIONS,
                        ),
                    ],
                )
            }
            "lan" => {
                let lan = &self.config.lan;
                (
                    FormKind::Lan,
                    "LAN discovery",
                    "Save",
                    vec![
                        forms::check("enabled", "Enable discovery", lan.enabled),
                        forms::text("listen", "TCP port", lan.listen_port),
                        forms::text("udp", "UDP beacon port", lan.udp_beacon_port),
                        forms::text(
                            "interface",
                            "Broadcast interface",
                            lan.broadcast_interface.as_deref().unwrap_or(""),
                        ),
                        forms::check(
                            "docker",
                            "Ignore Docker adapters",
                            lan.ignore_docker_interfaces,
                        ),
                        forms::special(
                            4,
                            "cidrs",
                            "Ignored IPv4 CIDRs",
                            lan.ignored_ipv4_cidrs
                                .iter()
                                .map(ToString::to_string)
                                .collect::<Vec<_>>()
                                .join("\n"),
                        ),
                    ],
                )
            }
            "hub" => {
                let hub = &self.config.embedded_hub;
                (
                    FormKind::Hub,
                    "Embedded hub",
                    "Save",
                    vec![
                        forms::check("enabled", "Enable hub", hub.enabled),
                        forms::text("host", "Bind address", &hub.bind_addr),
                        forms::text("port", "Port", hub.port),
                        forms::check("tls", "Use TLS", hub.use_tls),
                        forms::special(3, "secret", "Room secret", &hub.room_secret),
                    ],
                )
            }
            "add-profile" => (
                FormKind::ChooseProfile,
                "New connection",
                "Continue",
                vec![forms::choice(
                    "mode",
                    "Connection type",
                    forms::PROFILE_TYPES[0],
                    &forms::PROFILE_TYPES,
                )],
            ),
            "edit-profile" => {
                let profile_id = id()?;
                let profile = self
                    .config
                    .profiles
                    .iter()
                    .find(|profile| profile.id == profile_id)
                    .ok_or("Connection no longer exists")?;
                let (kind, fields) = forms::profile_form(Some(profile), 0, "");
                (kind, "Edit connection", "Save", fields)
            }
            "import" => (
                FormKind::Import,
                "Import invite",
                "Import",
                vec![forms::text("uri", "ClipboardNet invite URI", "")],
            ),
            _ => return Err(format!("Unknown action: {action}")),
        };
        self.form = Some(Form::open(ui, kind, title, submit, fields));
        Ok(())
    }

    fn submit(&mut self, ui: &HistoryWindow) -> Result<(), String> {
        let Some(form) = &self.form else {
            return Ok(());
        };
        let job = match form.kind {
            FormKind::ChooseProfile => {
                let mode = forms::PROFILE_TYPES
                    .iter()
                    .position(|candidate| *candidate == form.value("mode"))
                    .unwrap_or(0);
                let (kind, fields) =
                    forms::profile_form(None, mode, &self.engine.generate_new_room_code());
                self.form = Some(Form::open(
                    ui,
                    kind,
                    forms::PROFILE_TYPES[mode],
                    "Save",
                    fields,
                ));
                return Ok(());
            }
            FormKind::Settings(section) => Job::Settings(
                section,
                Box::new(form.update_settings(self.config.clone(), section)?),
            ),
            FormKind::Lan => Job::Lan(form.lan()?),
            FormKind::Hub => Job::Hub(form.hub()?),
            FormKind::Profile { .. } => Job::SaveProfile(form.profile()?),
            FormKind::Peer(id) => {
                let (muted, direction) = form.peer_settings();
                Job::PeerSettings(id, muted, direction)
            }
            FormKind::Import => Job::Import(form.value("uri")),
            FormKind::Share => {
                self.execute(Job::CopyText(form.value("uri")), false);
                return Ok(());
            }
            FormKind::LocalIp => Job::CopyText(form.value("ip")),
            FormKind::Confirm => self
                .confirmation
                .take()
                .ok_or("This action has already been submitted")?,
        };
        self.execute(job, true);
        Ok(())
    }
}

enum WindowAction {
    Focus(bool),
    Drag(bool),
    Drop(PathBuf),
}

thread_local! {
    static DROP_PATHS: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

fn handle_window_action(action: WindowAction) {
    with_app(|app| match action {
        WindowAction::Focus(focus) => app.focused = focus,
        WindowAction::Drag(dragging) => {
            if !app.demo && !app.busy {
                if let Some(window) = &app.window {
                    window.ui.set_dragging(dragging);
                }
            }
        }
        WindowAction::Drop(path) => {
            if let Some(window) = &app.window {
                window.ui.set_dragging(false);
            }
            if app.demo || app.busy {
                return;
            }
            let first = DROP_PATHS.with(|paths| {
                let mut paths = paths.borrow_mut();
                let first = paths.is_empty();
                paths.push(path);
                first
            });
            if first {
                Timer::single_shot(Duration::from_millis(40), || {
                    let paths = DROP_PATHS.with(|paths| std::mem::take(&mut *paths.borrow_mut()));
                    with_app(|app| app.execute(Job::SendFiles(paths), false));
                });
            }
        }
    });
}

fn list_ips(engine: &SyncEngine) -> String {
    engine
        .list_local_ips()
        .iter()
        .map(|interface| format!("{} · {}", interface.name, interface.ip))
        .collect::<Vec<_>>()
        .join("   ")
}
