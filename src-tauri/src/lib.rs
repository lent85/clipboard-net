mod commands;
mod main_window;
mod single_instance;
mod tray;

use clipnet_core::config::AppPaths;
use clipnet_core::engine::{EngineEvent, SyncEngine};
use clipnet_core::transport::OutboundPairState;
use clipnet_hub::embedded::DesktopHubProvider;
use commands::AppState;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager, WindowEvent};
use tauri_plugin_notification::NotificationExt;
use tracing_subscriber::EnvFilter;
use tray::{init_tray, TrayController};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .try_init();

    let start_minimized = std::env::args().any(|a| a == "--minimized");

    let builder = tauri::Builder::default().manage(main_window::MainWindow::default());
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(
        move |app, args, _cwd| {
            tracing::info!(
                args = ?args,
                "Secondary ClipboardNet instance detected; keeping primary instance active"
            );
            if single_instance::should_show_window(&args) {
                main_window::show(app);
            }
        },
    ));

    let app = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .setup(move |app| {
            let app_handle = app.handle().clone();
            let engine_setup = app.state::<AppState>().engine.clone();
            let tray_ctrl = Arc::new(TrayController::new());
            init_tray(&app_handle, engine_setup.clone())?;

            // Bridge SyncEngine events -> Tauri events + Tray + Notifications
            let mut rx = engine_setup.subscribe();
            let tc = tray_ctrl.clone();
            let ah = app_handle.clone();
            let eng_notify = engine_setup.clone();

            tauri::async_runtime::spawn(async move {
                loop {
                    match rx.recv().await {
                        Ok(EngineEvent::Snapshot(snap)) => {
                            tc.update_from_snapshot(&ah, snap.as_ref());
                            if ah.get_webview_window(main_window::LABEL).is_some() {
                                let _ = ah.emit("clipnet://snapshot", snap.as_ref());
                            }
                        }
                        Ok(EngineEvent::HistoryUpdated(history)) => {
                            if ah.get_webview_window(main_window::LABEL).is_some() {
                                let _ = ah.emit("clipnet://history", &history);
                            }
                        }
                        Ok(EngineEvent::TransfersUpdated(xfers)) => {
                            let _ = ah.emit("clipnet://transfers", &xfers);
                        }
                        Ok(EngineEvent::IncomingPairsUpdated(pairs)) => {
                            let _ = ah.emit("clipnet://pairing", &pairs);
                        }
                        Ok(EngineEvent::OutboundPairUpdated(info)) => {
                            let state = ah.state::<AppState>();
                            let mut active = state.outbound_pair.lock().unwrap();
                            if matches!(
                                info.state,
                                OutboundPairState::WaitingApproval
                                    | OutboundPairState::PinRequired
                                    | OutboundPairState::Verifying
                            ) {
                                *active = Some(info.clone());
                            } else if active
                                .as_ref()
                                .is_some_and(|pair| pair.session_id == info.session_id)
                            {
                                *active = None;
                            }
                            drop(active);
                            let _ = ah.emit("clipnet://outbound-pair", &info);
                        }
                        Ok(EngineEvent::Toast {
                            level,
                            title,
                            message,
                            from_remote,
                        }) => {
                            let payload = serde_json::json!({
                                "level": level,
                                "title": title,
                                "message": message,
                                "from_remote": from_remote
                            });
                            let _ = ah.emit("clipnet://toast", &payload);

                            if from_remote {
                                let cfg_now = eng_notify.get_config().await;
                                let focused = ah
                                    .get_webview_window("main")
                                    .and_then(|w| w.is_focused().ok())
                                    .unwrap_or(false);
                                if cfg_now.ui.notifications_enabled && !focused {
                                    let _ = ah
                                        .notification()
                                        .builder()
                                        .title(&title)
                                        .body(&message)
                                        .show();
                                }
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });

            let cfg = tauri::async_runtime::block_on(engine_setup.get_config());
            main_window::start(
                &app_handle,
                start_minimized || cfg.ui.start_minimized,
                cfg.ui.release_webview_on_close,
            );
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != main_window::LABEL {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let Some(state) = window.try_state::<AppState>() else {
                    return;
                };
                let eng = state.engine.clone();
                let ui = tauri::async_runtime::block_on(async move { eng.get_config().await.ui });
                if ui.minimize_to_tray {
                    if ui.release_webview_on_close {
                        main_window::closing_to_tray(window.app_handle());
                    } else {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                } else {
                    main_window::closing_to_exit(window.app_handle());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::get_config,
            commands::take_open_pair_requests,
            commands::get_outbound_pair,
            commands::update_config,
            commands::set_sync_direction,
            commands::get_history,
            commands::get_transfers,
            commands::get_incoming_pairs,
            commands::get_local_ips,
            commands::get_qr_share_uri,
            commands::copy_history_item,
            commands::resend_history_item,
            commands::toggle_pin_history,
            commands::delete_history_item,
            commands::clear_unpinned_history,
            commands::send_files,
            commands::approve_transfer,
            commands::reject_transfer,
            commands::cancel_transfer,
            commands::start_pairing,
            commands::submit_pair_pin,
            commands::respond_incoming_pair,
            commands::cancel_pairing,
            commands::update_peer_settings,
            commands::revoke_peer,
            commands::reconnect_lan_peer,
            commands::ping_peers,
            commands::update_lan_config,
            commands::update_embedded_hub,
            commands::save_profile,
            commands::delete_profile,
            commands::toggle_profile,
            commands::test_profile,
            commands::generate_room_code,
            commands::regenerate_identity,
            commands::import_invite_uri,
            commands::open_path_in_os,
            commands::export_diagnostics,
        ])
        .build(tauri::generate_context!())
        .expect("error while building ClipboardNet");

    let paths = AppPaths::resolve().expect("Failed to resolve application directories");
    let instance_lock = match single_instance::InstanceLock::try_acquire(&paths.data_dir) {
        Ok(Some(lock)) => Some(lock),
        Ok(None) => {
            tracing::info!(
                "Another ClipboardNet instance already holds the instance lock; exiting duplicate process"
            );
            app.cleanup_before_exit();
            return;
        }
        Err(err) => {
            tracing::warn!(
                "Could not acquire instance lock file ({err}); continuing with single-instance plugin"
            );
            None
        }
    };

    let engine = tauri::async_runtime::block_on(async {
        SyncEngine::start(paths, Some(Arc::new(DesktopHubProvider)), true).await
    })
    .expect("Failed to start ClipboardNet SyncEngine");

    app.manage(AppState {
        engine,
        outbound_pair: Mutex::new(None),
    });
    app.manage(single_instance::InstanceLockState::new(instance_lock));

    app.run(|app_handle, event| match event {
        tauri::RunEvent::ExitRequested {
            code: None, api, ..
        } => {
            if main_window::prevent_last_window_exit(app_handle) {
                api.prevent_exit();
            }
        }
        tauri::RunEvent::WindowEvent {
            label,
            event: WindowEvent::Destroyed,
            ..
        } if label == main_window::LABEL => {
            main_window::destroyed(app_handle);
        }
        tauri::RunEvent::Exit => {
            let engine = app_handle.state::<AppState>().engine.clone();
            tauri::async_runtime::block_on(engine.shutdown());
            if let Some(lock_state) = app_handle.try_state::<single_instance::InstanceLockState>() {
                lock_state.release();
            }
        }
        #[cfg(target_os = "macos")]
        tauri::RunEvent::Reopen {
            has_visible_windows,
            ..
        } => {
            if !has_visible_windows {
                main_window::show(app_handle);
            }
        }
        _ => {}
    });
}
