use eframe::egui;
use sysmon_core::snapshot::NetworkSnapshot;

use super::plot_utils::{human_bytes_per_sec, sparkline};

pub fn network_view(ui: &mut egui::Ui, network: &NetworkSnapshot) {
    ui.heading("Red");
    ui.separator();

    ui.label(format!(
        "Bajada: {} — Subida: {}",
        human_bytes_per_sec(network.down_bytes_per_sec),
        human_bytes_per_sec(network.up_bytes_per_sec),
    ));

    ui.columns(2, |columns| {
        columns[0].label("Bajada (bytes/seg)");
        sparkline(&mut columns[0], "net_down_history", &network.down_history, 70.0, None, (0.0, None));

        columns[1].label("Subida (bytes/seg)");
        sparkline(&mut columns[1], "net_up_history", &network.up_history, 70.0, None, (0.0, None));
    });
}
