use eframe::egui;
use sysmon_core::snapshot::CpuSnapshot;

use super::plot_utils::sparkline;

pub fn cpu_view(ui: &mut egui::Ui, cpu: &CpuSnapshot) {
    ui.heading("CPU por núcleo lógico");
    ui.separator();

    egui::Grid::new("cpu_core_grid")
        .num_columns(4)
        .spacing([16.0, 12.0])
        .show(ui, |ui| {
            for (i, (&percent, history)) in cpu
                .per_core_percent
                .iter()
                .zip(cpu.per_core_history.iter())
                .enumerate()
            {
                ui.vertical(|ui| {
                    ui.label(format!("Núcleo {i} — {percent:.0}%"));
                    sparkline(
                        ui,
                        &format!("cpu_core_{i}"),
                        history,
                        60.0,
                        Some(150.0),
                        (0.0, Some(100.0)),
                    );
                });
                if (i + 1) % 4 == 0 {
                    ui.end_row();
                }
            }
        });
}
