#![allow(dead_code)]

mod app;
mod data;
mod editor;
mod export;
mod fonts;
mod model;
mod render;
mod theme;

use app::CertificateStudioApp;

fn main() -> eframe::Result {
    tracing_subscriber::fmt::init();

    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1366.0, 768.0])
            .with_min_inner_size([1024.0, 640.0])
            .with_decorations(false)
            .with_title("Monak"),
        ..Default::default()
    };

    eframe::run_native(
        "Monak",
        native_options,
        Box::new(|cc| Ok(Box::new(CertificateStudioApp::new(cc)))),
    )
}
