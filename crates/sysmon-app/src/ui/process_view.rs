use eframe::egui;
use egui_extras::{Column, TableBuilder};
use sysmon_core::process::ProcessInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessSortColumn {
    Name,
    Pid,
    Cpu,
    Memory,
}

pub struct ProcessSortState {
    pub column: ProcessSortColumn,
    pub descending: bool,
}

impl Default for ProcessSortState {
    fn default() -> Self {
        Self {
            column: ProcessSortColumn::Cpu,
            descending: true,
        }
    }
}

fn sort_header_button(
    ui: &mut egui::Ui,
    sort: &mut ProcessSortState,
    label: &str,
    column: ProcessSortColumn,
) {
    let marker = if sort.column == column {
        if sort.descending { " \u{25bc}" } else { " \u{25b2}" }
    } else {
        ""
    };
    if ui.button(format!("{label}{marker}")).clicked() {
        if sort.column == column {
            sort.descending = !sort.descending;
        } else {
            sort.column = column;
            sort.descending = true;
        }
    }
}

/// Dibuja la tabla de procesos. Devuelve `Some((pid, nombre))` si el
/// usuario pulsó "Finalizar" en una fila — la confirmación real ocurre en
/// `app.rs`, aquí solo se reporta la intención, nunca se termina el proceso
/// desde esta función.
pub fn process_view(
    ui: &mut egui::Ui,
    processes: &[ProcessInfo],
    sort: &mut ProcessSortState,
) -> Option<(u32, String)> {
    let mut sorted: Vec<&ProcessInfo> = processes.iter().collect();
    sorted.sort_by(|a, b| {
        let ord = match sort.column {
            ProcessSortColumn::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            ProcessSortColumn::Pid => a.pid.cmp(&b.pid),
            ProcessSortColumn::Cpu => a
                .cpu_percent
                .partial_cmp(&b.cpu_percent)
                .unwrap_or(std::cmp::Ordering::Equal),
            ProcessSortColumn::Memory => a.working_set_bytes.cmp(&b.working_set_bytes),
        };
        if sort.descending { ord.reverse() } else { ord }
    });

    ui.heading(format!("Procesos ({})", processes.len()));
    ui.separator();

    let mut terminate_request = None;

    TableBuilder::new(ui)
        .striped(true)
        .column(Column::remainder().at_least(160.0))
        .column(Column::auto().at_least(70.0))
        .column(Column::auto().at_least(70.0))
        .column(Column::auto().at_least(90.0))
        .column(Column::auto().at_least(90.0))
        .header(24.0, |mut header| {
            header.col(|ui| sort_header_button(ui, sort, "Nombre", ProcessSortColumn::Name));
            header.col(|ui| sort_header_button(ui, sort, "PID", ProcessSortColumn::Pid));
            header.col(|ui| sort_header_button(ui, sort, "CPU %", ProcessSortColumn::Cpu));
            header.col(|ui| sort_header_button(ui, sort, "Memoria", ProcessSortColumn::Memory));
            header.col(|ui| {
                ui.label("");
            });
        })
        .body(|body| {
            body.rows(22.0, sorted.len(), |mut row| {
                let process = sorted[row.index()];
                row.col(|ui| {
                    ui.label(&process.name);
                });
                row.col(|ui| {
                    ui.label(process.pid.to_string());
                });
                row.col(|ui| {
                    ui.label(format!("{:.1}%", process.cpu_percent));
                });
                row.col(|ui| {
                    ui.label(format!("{} MB", process.working_set_bytes / 1_048_576));
                });
                row.col(|ui| {
                    if ui.button("Finalizar").clicked() {
                        terminate_request = Some((process.pid, process.name.clone()));
                    }
                });
            });
        });

    terminate_request
}
