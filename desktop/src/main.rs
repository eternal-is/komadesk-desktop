#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod db;
mod models;
mod smoke;
mod sources;
mod suggest;
mod worker;

use eframe::egui;

fn main() -> eframe::Result<()> {
    env_logger_init();

    if std::env::args().any(|arg| arg == "--smoke-test") {
        match smoke::run() {
            Ok(()) => std::process::exit(0),
            Err(err) => {
                eprintln!("SMOKE TEST FAILED: {err:#}");
                std::process::exit(1);
            }
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("KomaDesk — Native Manga Reader")
        .with_app_id("komadesk")
        .with_inner_size([1460.0, 920.0])
        .with_min_inner_size([1040.0, 680.0]);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "KomaDesk",
        options,
        Box::new(|cc| Ok(Box::new(app::KomaDeskApp::new(cc)))),
    )
}

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn env_logger_init() {
    // Keep dependency logging quiet unless RUST_LOG is explicitly set.
    if std::env::var("RUST_LOG").is_err() {
        std::env::set_var("RUST_LOG", "warn");
    }
}
