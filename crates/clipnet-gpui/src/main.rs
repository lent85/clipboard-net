#![cfg_attr(
    all(windows, not(debug_assertions), not(test)),
    windows_subsystem = "windows"
)]

mod app;
mod demo;
mod forms;
mod history;
mod icons;
mod input;
mod jobs;
mod platform;
mod profile;
mod theme;
mod ui;
mod views;

use clipnet_core::{config::AppPaths, engine::SyncEngine};
use clipnet_hub::embedded::DesktopHubProvider;
use std::{error::Error, sync::Arc};
use tracing_subscriber::EnvFilter;

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}: {error}", profile::APP_NAME);
            #[cfg(windows)]
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title(profile::APP_NAME)
                .set_description(error.to_string())
                .show();
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut demo = false;
    let mut minimized = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--demo" => demo = true,
            "--minimized" => minimized = true,
            "--version" | "-V" => {
                println!("{} {}", profile::APP_NAME, profile::APP_VERSION);
                return Ok(());
            }
            "--help" | "-h" => {
                println!("Usage: clipnet-gpui [--demo] [--minimized] [--version]");
                return Ok(());
            }
            _ => return Err(format!("Unrecognized argument: {arg}").into()),
        }
    }
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()))
        .init();

    let temp = demo.then(tempfile::tempdir).transpose()?;
    let paths = if let Some(dir) = &temp {
        AppPaths::from_roots(dir.path().join("config"), dir.path().join("data"))?
    } else {
        profile::resolve()?
    };
    let Some(instance) = platform::Instance::acquire(&paths.data_dir, minimized)? else {
        return Ok(());
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    if demo {
        runtime.block_on(demo::prepare(&paths))?;
    } else {
        profile::initialize(&paths)?;
    }
    let engine = runtime.block_on(SyncEngine::start(
        paths,
        Some(Arc::new(DesktopHubProvider)),
        !demo,
    ))?;
    app::run(runtime, engine, instance, demo, minimized)
}
