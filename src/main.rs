#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art;
mod config;
mod history;
mod lineup;
mod local;
mod model;
mod soloist;
mod spotify;
mod ui;
mod update;

use eframe::egui;

fn icon() -> egui::IconData {
    let img = image::load_from_memory(include_bytes!("../assets/icon128.png"))
        .map(|i| i.to_rgba8())
        .unwrap_or_else(|_| image::RgbaImage::new(1, 1));
    let (width, height) = img.dimensions();
    egui::IconData { rgba: img.into_raw(), width, height }
}

fn main() -> eframe::Result {
    // After an update restart, let the previous instance close first.
    update::wait_for_previous(&std::env::args().collect::<Vec<_>>());
    // Log to %LOCALAPPDATA%\\Resona\\resona.log (the release build has no console).
    let log_dir = config::cache_root();
    let _ = std::fs::create_dir_all(&log_dir);
    let mut b = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn,resona=info"));
    // Keep the previous run's log next to the new one.
    // Previews get their own log, so they never touch the log of a running Resona.
    let name = if std::env::var("RESONA_PREVIEW").is_ok() { "resona-preview" } else { "resona" };
    let _ = std::fs::rename(log_dir.join(format!("{name}.log")), log_dir.join(format!("{name}.previous.log")));
    if let Ok(f) = std::fs::File::create(log_dir.join(format!("{name}.log"))) {
        b.target(env_logger::Target::Pipe(Box::new(f)));
    }
    b.init();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Resona")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1180.0, 720.0])
            .with_icon(icon())
            .with_decorations(false),
        ..Default::default()
    };
    eframe::run_native("Resona", options, Box::new(|cc| Ok(Box::new(ui::App::new(cc)))))
}
