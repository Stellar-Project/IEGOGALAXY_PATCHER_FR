mod app;
mod config;
mod installer;
mod logging;
mod manifest;

pub fn run() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([700.0, 650.0])
            .with_min_inner_size([640.0, 560.0])
            .with_title("IEGO Galaxy Patcher FR"),
        ..Default::default()
    };

    eframe::run_native(
        "IEGO Galaxy Patcher FR",
        options,
        Box::new(|cc| Ok(Box::new(app::PatcherApp::new(cc)))),
    )
}
