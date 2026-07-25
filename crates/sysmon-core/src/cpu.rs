use std::mem::size_of;

use windows::Wdk::System::SystemInformation::{
    NtQuerySystemInformation, SystemProcessorPerformanceInformation,
};
use windows::Win32::System::Threading::{ALL_PROCESSOR_GROUPS, GetActiveProcessorCount};
use windows::Win32::System::WindowsProgramming::SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION;

#[derive(Debug, Clone, Copy, Default)]
struct RawCoreTimes {
    idle: i64,
    kernel: i64,
    user: i64,
}

/// Mantiene la muestra anterior de tiempos de CPU por núcleo lógico para
/// poder calcular deltas entre dos lecturas de `NtQuerySystemInformation`.
pub struct CpuSampler {
    core_count: usize,
    previous: Vec<RawCoreTimes>,
}

impl CpuSampler {
    pub fn new() -> Self {
        let core_count = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) } as usize;
        Self {
            core_count,
            previous: Vec::new(),
        }
    }

    pub fn core_count(&self) -> usize {
        self.core_count
    }

    fn query_raw(&self) -> Option<Vec<RawCoreTimes>> {
        let mut buf = vec![SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION::default(); self.core_count];
        let mut return_length: u32 = 0;

        let status = unsafe {
            NtQuerySystemInformation(
                SystemProcessorPerformanceInformation,
                buf.as_mut_ptr().cast(),
                (buf.len() * size_of::<SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION>()) as u32,
                &mut return_length,
            )
        };

        if status.is_err() {
            return None;
        }

        Some(
            buf.into_iter()
                .map(|c| RawCoreTimes {
                    idle: c.IdleTime,
                    kernel: c.KernelTime,
                    user: c.UserTime,
                })
                .collect(),
        )
    }

    /// Devuelve el % de uso (0.0..=100.0) de cada núcleo lógico desde la
    /// última llamada a `sample`. La primera llamada no tiene una muestra
    /// previa con la que comparar y devuelve ceros.
    pub fn sample(&mut self) -> Vec<f32> {
        let Some(current) = self.query_raw() else {
            return vec![0.0; self.core_count];
        };

        if self.previous.len() != current.len() {
            self.previous = current;
            return vec![0.0; self.core_count];
        }

        let percentages = current
            .iter()
            .zip(self.previous.iter())
            .map(|(cur, prev)| {
                // KernelTime ya incluye IdleTime (igual semántica que GetSystemTimes),
                // así que el total no debe sumar IdleTime de nuevo.
                let total_delta = (cur.kernel - prev.kernel) + (cur.user - prev.user);
                let idle_delta = cur.idle - prev.idle;
                if total_delta <= 0 {
                    0.0
                } else {
                    let busy = (total_delta - idle_delta).max(0) as f32;
                    (busy / total_delta as f32) * 100.0
                }
            })
            .collect();

        self.previous = current;
        percentages
    }
}

impl Default for CpuSampler {
    fn default() -> Self {
        Self::new()
    }
}
