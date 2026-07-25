use eframe::egui;
use sysmon_core::snapshot::DiskSnapshot;

use super::plot_utils::{human_bytes_per_sec, sparkline};

pub fn disk_view(ui: &mut egui::Ui, disk: &DiskSnapshot) {
    ui.heading("Disco");
    ui.separator();

    ui.label(format!(
        "Lectura: {} — Escritura: {}",
        human_bytes_per_sec(disk.read_bytes_per_sec),
        human_bytes_per_sec(disk.write_bytes_per_sec),
    ));

    ui.columns(2, |columns| {
        columns[0].label("Lectura (bytes/seg)");
        sparkline(&mut columns[0], "disk_read_history", &disk.read_history, 70.0, None, (0.0, None));

        columns[1].label("Escritura (bytes/seg)");
        sparkline(&mut columns[1], "disk_write_history", &disk.write_history, 70.0, None, (0.0, None));
    });
}
