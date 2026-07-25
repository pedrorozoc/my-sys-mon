use std::ffi::c_void;
use std::ptr;

use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIfTable2, MIB_IF_TABLE2,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;

/// Tipo de interfaz IANA para loopback (RFC 1213 ifType) — se excluye del
/// total porque no representa tráfico de red real.
const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;

#[derive(Debug, Clone, Copy, Default)]
struct NetworkTotals {
    in_bytes: u64,
    out_bytes: u64,
}

/// Suma los octetos entrantes/salientes de todos los adaptadores físicos
/// activos (excluye loopback y adaptadores caídos).
fn query_totals() -> Option<NetworkTotals> {
    let mut table_ptr: *mut MIB_IF_TABLE2 = ptr::null_mut();
    let err = unsafe { GetIfTable2(&mut table_ptr) };
    if err.is_err() || table_ptr.is_null() {
        return None;
    }

    let totals = unsafe {
        let num_entries = (*table_ptr).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table_ptr).Table.as_ptr(), num_entries);

        rows.iter()
            .filter(|row| row.OperStatus == IfOperStatusUp && row.Type != IF_TYPE_SOFTWARE_LOOPBACK)
            .fold(NetworkTotals::default(), |mut acc, row| {
                acc.in_bytes += row.InOctets;
                acc.out_bytes += row.OutOctets;
                acc
            })
    };

    unsafe { FreeMibTable(table_ptr as *const c_void) };
    Some(totals)
}

/// Mantiene la muestra anterior de octetos totales para poder calcular
/// bytes/seg entre dos lecturas de `GetIfTable2`.
pub struct NetworkSampler {
    previous: Option<NetworkTotals>,
}

impl NetworkSampler {
    pub fn new() -> Self {
        Self { previous: None }
    }

    /// Devuelve (bytes/seg de bajada, bytes/seg de subida) desde la última
    /// llamada. La primera llamada no tiene punto de referencia y devuelve (0, 0).
    pub fn sample(&mut self, elapsed_secs: f32) -> (f32, f32) {
        let Some(current) = query_totals() else {
            return (0.0, 0.0);
        };

        let rates = match self.previous {
            Some(prev) if elapsed_secs > 0.0 => (
                current.in_bytes.saturating_sub(prev.in_bytes) as f32 / elapsed_secs,
                current.out_bytes.saturating_sub(prev.out_bytes) as f32 / elapsed_secs,
            ),
            _ => (0.0, 0.0),
        };

        self.previous = Some(current);
        rates
    }
}

impl Default for NetworkSampler {
    fn default() -> Self {
        Self::new()
    }
}
