use std::mem::size_of;

use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

#[derive(Debug, Clone, Copy, Default)]
pub struct MemoryInfo {
    pub total_physical_bytes: u64,
    pub available_physical_bytes: u64,
    /// Porcentaje de uso reportado por el sistema (0..=100).
    pub used_percent: f32,
    pub commit_total_bytes: u64,
    pub commit_limit_bytes: u64,
    pub cached_bytes: u64,
}

/// Lee el estado actual de memoria física y de compromiso (commit).
/// Devuelve `None` si alguna de las dos llamadas de Win32 falla.
pub fn query_memory() -> Option<MemoryInfo> {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut status) }.ok()?;

    let mut perf = PERFORMANCE_INFORMATION {
        cb: size_of::<PERFORMANCE_INFORMATION>() as u32,
        ..Default::default()
    };
    unsafe { GetPerformanceInfo(&mut perf, perf.cb) }.ok()?;

    let page_size = perf.PageSize as u64;

    Some(MemoryInfo {
        total_physical_bytes: status.ullTotalPhys,
        available_physical_bytes: status.ullAvailPhys,
        used_percent: status.dwMemoryLoad as f32,
        commit_total_bytes: perf.CommitTotal as u64 * page_size,
        commit_limit_bytes: perf.CommitLimit as u64 * page_size,
        cached_bytes: perf.SystemCache as u64 * page_size,
    })
}
