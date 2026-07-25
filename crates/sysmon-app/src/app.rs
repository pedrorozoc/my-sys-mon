use std::time::Duration;

use eframe::egui;
use sysmon_core::Sampler;

use crate::ui::{ProcessSortState, cpu_view, disk_view, memory_view, network_view, process_view};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Resources,
    Processes,
}

pub struct MonitorApp {
    sampler: Sampler,
    active_tab: Tab,
    process_sort: ProcessSortState,
    /// Proceso a punto de finalizarse, pendiente de confirmación explícita
    /// en el diálogo modal. Nunca se llama a `terminate` sin pasar por aquí.
    pending_termination: Option<(u32, String)>,
}

impl MonitorApp {
    pub fn new() -> Self {
        Self {
            sampler: Sampler::start(),
            active_tab: Tab::Resources,
            process_sort: ProcessSortState::default(),
            pending_termination: None,
        }
    }
}

impl eframe::App for MonitorApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let snapshot = self.sampler.latest();

        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.active_tab, Tab::Resources, "Recursos");
            ui.selectable_value(&mut self.active_tab, Tab::Processes, "Procesos");
        });
        ui.separator();

        match self.active_tab {
            Tab::Resources => {
                egui::ScrollArea::vertical()
                    .id_salt("resources_scroll")
                    .show(ui, |ui| {
                        cpu_view(ui, &snapshot.cpu);
                        ui.add_space(12.0);
                        memory_view(ui, &snapshot.memory);
                        ui.add_space(12.0);
                        disk_view(ui, &snapshot.disk);
                        ui.add_space(12.0);
                        network_view(ui, &snapshot.network);
                    });
            }
            Tab::Processes => {
                if let Some((pid, name)) =
                    process_view(ui, &snapshot.processes, &mut self.process_sort)
                {
                    self.pending_termination = Some((pid, name));
                }
            }
        }

        if let Some((pid, name)) = self.pending_termination.clone() {
            let mut cancel = false;
            let mut confirm = false;

            egui::Window::new("Confirmar finalización")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ui.ctx(), |ui| {
                    ui.label(format!(
                        "¿Seguro que quieres finalizar \"{name}\" (PID {pid})?"
                    ));
                    ui.label("Se perderá cualquier trabajo no guardado en ese proceso.");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancelar").clicked() {
                            cancel = true;
                        }
                        if ui
                            .add(egui::Button::new("Finalizar").fill(egui::Color32::DARK_RED))
                            .clicked()
                        {
                            confirm = true;
                        }
                    });
                });

            if confirm {
                let _ = sysmon_core::process::terminate(pid);
                self.pending_termination = None;
            } else if cancel {
                self.pending_termination = None;
            }
        }

        // El muestreo corre a 1 Hz; no hace falta redibujar a la frecuencia
        // de refresco de la pantalla, así se ahorra CPU/batería.
        ui.ctx().request_repaint_after(Duration::from_millis(200));
    }
}
