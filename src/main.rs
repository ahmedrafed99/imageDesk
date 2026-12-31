//! ImageDesk window. `imagedesk [image]`

// No console window behind the app when launched from Explorer.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;

use std::path::PathBuf;

use eframe::egui;
use imagedesk::APP_NAME;

const ICON: &[u8] = include_bytes!("../assets/icon.ico");

fn window_icon() -> Option<egui::IconData> {
    let rgba = image::load_from_memory(ICON).ok()?.to_rgba8();
    Some(egui::IconData {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

fn main() -> eframe::Result {
    let initial = std::env::args_os().nth(1).map(PathBuf::from);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_inner_size([1100.0, 750.0])
        .with_min_inner_size([640.0, 420.0]);
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(&cc.egui_ctx, initial)))),
    )
}
