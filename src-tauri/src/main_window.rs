use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, WebviewWindowBuilder};

pub const LABEL: &str = "main";

#[derive(Default)]
struct Lifecycle {
    ready: bool,
    creating: bool,
    closing_to_tray: bool,
    prevent_last_window_exit: bool,
    show_requested: bool,
}

#[derive(Default)]
pub struct MainWindow {
    lifecycle: Mutex<Lifecycle>,
    pair_requests: AtomicBool,
}

pub fn start(app: &AppHandle, start_hidden: bool, release_webview: bool) {
    let controller = app.state::<MainWindow>();
    let pending = {
        let mut state = controller.lifecycle.lock().unwrap();
        state.ready = true;
        state.show_requested
    };
    if pending || !start_hidden || !release_webview {
        ensure(app, pending || !start_hidden);
    }
}

pub fn show(app: &AppHandle) {
    ensure(app, true);
}

pub fn show_pair_requests(app: &AppHandle) {
    app.state::<MainWindow>()
        .pair_requests
        .store(true, Ordering::Release);
    show(app);
    let _ = app.emit_to(LABEL, "clipnet://open-pair-requests", ());
}

pub fn take_pair_request_open(app: &AppHandle) -> bool {
    app.state::<MainWindow>()
        .pair_requests
        .swap(false, Ordering::AcqRel)
}

fn ensure(app: &AppHandle, visible: bool) {
    let controller = app.state::<MainWindow>();
    let mut state = controller.lifecycle.lock().unwrap();
    state.show_requested |= visible;
    if !state.ready || state.creating || state.closing_to_tray {
        return;
    }
    if let Some(window) = app.get_webview_window(LABEL) {
        let show = std::mem::take(&mut state.show_requested);
        drop(state);
        if show {
            present(&window);
        }
        return;
    }
    state.creating = true;
    drop(state);

    // Building WebView2 from a synchronous event callback can deadlock on Windows.
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let config = app
            .config()
            .app
            .windows
            .iter()
            .find(|window| window.label == LABEL)
            .expect("missing main window config");
        let result = WebviewWindowBuilder::from_config(&app, config)
            .and_then(|builder| builder.visible(false).build());
        let show = {
            let controller = app.state::<MainWindow>();
            let mut state = controller.lifecycle.lock().unwrap();
            state.creating = false;
            std::mem::take(&mut state.show_requested)
        };
        match result {
            Ok(window) if show => present(&window),
            Ok(_) => {}
            Err(error) => tracing::error!(%error, "Couldn't create the ClipboardNet window"),
        }
    });
}

fn present(window: &WebviewWindow) {
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

pub fn closing_to_tray(app: &AppHandle) {
    let controller = app.state::<MainWindow>();
    let mut state = controller.lifecycle.lock().unwrap();
    state.closing_to_tray = true;
    state.prevent_last_window_exit = true;
}

pub fn destroyed(app: &AppHandle) {
    let controller = app.state::<MainWindow>();
    let reopen = {
        let mut state = controller.lifecycle.lock().unwrap();
        state.closing_to_tray = false;
        state.show_requested
    };
    if reopen {
        show(app);
    }
}

pub fn prevent_last_window_exit(app: &AppHandle) -> bool {
    let controller = app.state::<MainWindow>();
    let mut state = controller.lifecycle.lock().unwrap();
    std::mem::take(&mut state.prevent_last_window_exit)
}

pub fn closing_to_exit(app: &AppHandle) {
    app.state::<MainWindow>()
        .lifecycle
        .lock()
        .unwrap()
        .prevent_last_window_exit = false;
}
