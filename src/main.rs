#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art;
mod config;
mod history;
mod lineup;
mod local;
mod model;
mod soloist;
mod spotify;
#[cfg(windows)]
mod trim;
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

/// Which graphics API to draw with. By default every available one is loaded (Vulkan, DirectX 12
/// and OpenGL), and each driver costs memory, though only one is used. Vulkan is the lightest
/// here, so it's used whenever the PC has a working Vulkan driver; otherwise DirectX 12 (OpenGL
/// on Linux).
/// `WGPU_BACKEND` (vulkan, dx12, gl) overrides the choice.
fn graphics_backend() -> eframe::wgpu::Backends {
    use eframe::wgpu;
    if let Some(b) = wgpu::Backends::from_env() {
        return b;
    }
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN));
    let vulkan = adapters.iter().any(|a| a.get_info().device_type != wgpu::DeviceType::Cpu);
    log::info!("graphics: {}", if vulkan { "Vulkan" } else { "no Vulkan driver, using the fallback" });
    // Without a GPU driver, Linux still has OpenGL or a software Vulkan (Mesa) to draw with.
    let fallback = if cfg!(windows) {
        wgpu::Backends::DX12 | wgpu::Backends::GL
    } else {
        wgpu::Backends::GL | wgpu::Backends::VULKAN
    };
    if vulkan { wgpu::Backends::VULKAN } else { fallback }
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
    let mut wgpu_options = eframe::egui_wgpu::WgpuConfiguration::default();
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut wgpu_options.wgpu_setup {
        setup.instance_descriptor.backends = graphics_backend();
        // A music player draws little: ask the driver for small memory blocks, not big ones.
        let base = setup.device_descriptor.clone();
        setup.device_descriptor = std::sync::Arc::new(move |adapter| eframe::wgpu::DeviceDescriptor {
            memory_hints: eframe::wgpu::MemoryHints::MemoryUsage,
            ..base(adapter)
        });
    }
    let options = eframe::NativeOptions {
        wgpu_options,
        // Resona brings its own fallback fonts (see ui::theme).
        system_font_fallback: false,
        viewport: egui::ViewportBuilder::default()
            .with_title("Resona")
            // Matches resona.desktop on Linux, so the window gets Resona's icon and name.
            .with_app_id("resona")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1180.0, 720.0])
            .with_icon(icon())
            .with_decorations(false),
        ..Default::default()
    };
    eframe::run_native("Resona", options, Box::new(|cc| Ok(Box::new(ui::App::new(cc)))))
}
