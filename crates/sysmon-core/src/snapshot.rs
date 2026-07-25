use std::collections::VecDeque;
use std::sync::Arc;

use crate::process::ProcessInfo;

/// Cuántas muestras se conservan para las gráficas de tendencia (60 = 60s a 1 muestra/seg).
pub const HISTORY_LEN: usize = 60;

/// Buffer circular de tamaño fijo usado para las series históricas de cada métrica.
#[derive(Debug, Clone)]
pub struct History {
    buf: VecDeque<f32>,
    cap: usize,
}

impl History {
    pub fn new(cap: usize) -> Self {
        Self {
            buf: VecDeque::with_capacity(cap),
            cap,
        }
    }

    pub fn push(&mut self, value: f32) {
        if self.buf.len() == self.cap {
            self.buf.pop_front();
        }
        self.buf.push_back(value);
    }

    pub fn values(&self) -> &VecDeque<f32> {
        &self.buf
    }
}

impl Default for History {
    fn default() -> Self {
        Self::new(HISTORY_LEN)
    }
}

#[derive(Debug, Clone, Default)]
pub struct CpuSnapshot {
    /// Uso actual por núcleo lógico (0.0..=100.0).
    pub per_core_percent: Vec<f32>,
    /// Histórico por núcleo lógico, mismo orden que `per_core_percent`.
    pub per_core_history: Vec<History>,
}

#[derive(Debug, Clone, Default)]
pub struct MemorySnapshot {
    pub total_physical_bytes: u64,
    pub available_physical_bytes: u64,
    pub used_percent: f32,
    pub commit_total_bytes: u64,
    pub commit_limit_bytes: u64,
    pub cached_bytes: u64,
    pub used_percent_history: History,
}

#[derive(Debug, Clone, Default)]
pub struct DiskSnapshot {
    pub read_bytes_per_sec: f32,
    pub write_bytes_per_sec: f32,
    pub read_history: History,
    pub write_history: History,
}

#[derive(Debug, Clone, Default)]
pub struct NetworkSnapshot {
    pub down_bytes_per_sec: f32,
    pub up_bytes_per_sec: f32,
    pub down_history: History,
    pub up_history: History,
}

#[derive(Debug, Clone, Default)]
pub struct SystemSnapshot {
    pub cpu: CpuSnapshot,
    pub memory: MemorySnapshot,
    pub disk: DiskSnapshot,
    pub network: NetworkSnapshot,
    /// `Arc<[..]>` en vez de `Vec<..>`: puede haber cientos de procesos y el
    /// resto del snapshot ya se clona una vez por segundo — así el clon
    /// solo copia el puntero, no la lista completa.
    pub processes: Arc<[ProcessInfo]>,
}
