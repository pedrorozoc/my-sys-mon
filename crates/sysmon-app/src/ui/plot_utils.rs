use eframe::egui;
use egui_plot::{Line, Plot, PlotPoints};
use sysmon_core::snapshot::History;

/// Dibuja una gráfica de línea pequeña ("sparkline") a partir de un
/// histórico de valores. `y_bounds` fija el piso del eje Y y, opcionalmente,
/// el techo (para métricas en % como CPU/memoria); si el techo es `None`,
/// el eje se autoajusta al valor máximo visible (para tasas en bytes/seg).
/// `width` fija un ancho (en vez del ancho disponible del contenedor) —
/// necesario dentro de un `Grid`, donde la última columna se estira para
/// llenar el espacio restante y descuadraría las demás celdas.
pub fn sparkline(
    ui: &mut egui::Ui,
    id: &str,
    history: &History,
    height: f32,
    width: Option<f32>,
    y_bounds: (f64, Option<f64>),
) {
    let points: Vec<f32> = history.values().iter().copied().collect();

    let mut plot = Plot::new(id)
        .height(height)
        .allow_zoom(false)
        .allow_drag(false)
        .allow_scroll(false)
        .show_axes([false, true])
        .show_grid([false, true])
        .include_y(y_bounds.0);
    if let Some(w) = width {
        plot = plot.width(w);
    }
    if let Some(max) = y_bounds.1 {
        plot = plot.include_y(max);
    }

    plot.show(ui, |plot_ui| {
        plot_ui.line(Line::new("", PlotPoints::from_ys_f32(&points)));
    });
}

pub fn human_bytes_per_sec(v: f32) -> String {
    if v >= 1_048_576.0 {
        format!("{:.2} MB/s", v / 1_048_576.0)
    } else {
        format!("{:.1} KB/s", v / 1024.0)
    }
}
