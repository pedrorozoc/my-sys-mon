mod app;
mod ui;

use app::MonitorApp;

fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([720.0, 560.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Monitor de Sistema",
        native_options,
        Box::new(|_cc| Ok(Box::new(MonitorApp::new()))),
    )
}
