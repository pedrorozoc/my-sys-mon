use eframe::egui;
use sysmon_core::snapshot::MemorySnapshot;

use super::plot_utils::sparkline;

pub fn memory_view(ui: &mut egui::Ui, memory: &MemorySnapshot) {
    ui.heading("Memoria");
    ui.separator();

    let used_mb = (memory.total_physical_bytes - memory.available_physical_bytes) / 1_048_576;
    let total_mb = memory.total_physical_bytes / 1_048_576;

    ui.label(format!(
        "{:.0}% en uso — {used_mb} / {total_mb} MB física",
        memory.used_percent
    ));
    ui.label(format!(
        "Compromiso (commit): {} / {} MB",
        memory.commit_total_bytes / 1_048_576,
        memory.commit_limit_bytes / 1_048_576,
    ));
    ui.label(format!("Caché: {} MB", memory.cached_bytes / 1_048_576));

    sparkline(
        ui,
        "memory_history",
        &memory.used_percent_history,
        80.0,
        None,
        (0.0, Some(100.0)),
    );
}
