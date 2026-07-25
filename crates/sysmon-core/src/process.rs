use std::collections::HashMap;
use std::sync::Arc;

use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
use windows::Win32::Foundation::{CloseHandle, STATUS_INFO_LENGTH_MISMATCH, UNICODE_STRING};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
use windows::Win32::System::WindowsProgramming::SYSTEM_PROCESS_INFORMATION;

#[derive(Debug, Clone)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    /// 0.0..=100.0 * núcleos_lógicos (como Task Manager: un proceso con
    /// varios hilos puede superar 100%).
    pub cpu_percent: f32,
    pub working_set_bytes: u64,
}

#[derive(Debug, Clone, Copy)]
struct RawProcessTimes {
    kernel: i64,
    user: i64,
}

/// `winternl.h` no documenta estos campos y los oculta dentro de
/// `Reserved1: [u8; 48]`, pero su layout es estable desde Windows Vista
/// (es el mismo que usan Process Explorer/Process Hacker):
/// WorkingSetPrivateSize(8) + HardFaultCount(4) + NumberOfThreadsHighWatermark(4)
/// + CycleTime(8) + CreateTime(8) + UserTime(8) + KernelTime(8) = 48 bytes.
fn read_times(reserved1: &[u8; 48]) -> RawProcessTimes {
    let user = i64::from_ne_bytes(reserved1[32..40].try_into().unwrap());
    let kernel = i64::from_ne_bytes(reserved1[40..48].try_into().unwrap());
    RawProcessTimes { kernel, user }
}

/// # Safety
/// `unicode.Buffer` debe apuntar a `unicode.Length` bytes válidos (o ser
/// nulo), como garantiza `NtQuerySystemInformation` para cada entrada.
unsafe fn read_image_name(unicode: &UNICODE_STRING) -> String {
    if unicode.Buffer.is_null() || unicode.Length == 0 {
        return "System Idle Process".to_string();
    }
    let len_u16 = (unicode.Length / 2) as usize;
    let slice = unsafe { std::slice::from_raw_parts(unicode.Buffer.0, len_u16) };
    String::from_utf16_lossy(slice)
}

fn query_raw() -> Option<Vec<u8>> {
    let mut buf_len: u32 = 256 * 1024;

    loop {
        let mut buf = vec![0u8; buf_len as usize];
        let mut return_length: u32 = 0;

        let status = unsafe {
            NtQuerySystemInformation(
                SystemProcessInformation,
                buf.as_mut_ptr().cast(),
                buf_len,
                &mut return_length,
            )
        };

        if status.is_ok() {
            buf.truncate(return_length as usize);
            return Some(buf);
        }
        if status == STATUS_INFO_LENGTH_MISMATCH && return_length > 0 {
            // El número de procesos cambia constantemente; se reintenta con
            // el tamaño que el propio kernel reportó como necesario.
            buf_len = return_length + 64 * 1024;
            continue;
        }
        return None;
    }
}

/// Mantiene los tiempos de CPU por PID de la muestra anterior para calcular
/// deltas, igual que `CpuSampler` con los núcleos lógicos.
pub struct ProcessSampler {
    previous: HashMap<u32, RawProcessTimes>,
    core_count: usize,
}

impl ProcessSampler {
    pub fn new(core_count: usize) -> Self {
        Self {
            previous: HashMap::new(),
            core_count: core_count.max(1),
        }
    }

    /// Devuelve la lista de procesos con su % de CPU desde la última
    /// llamada. Los PID nuevos (sin muestra previa) reportan 0%. Los PID
    /// que ya no existen simplemente no aparecen — no hace falta podarlos.
    pub fn sample(&mut self, elapsed_secs: f32) -> Arc<[ProcessInfo]> {
        let Some(buf) = query_raw() else {
            return Arc::from(Vec::new());
        };

        let mut result = Vec::new();
        let mut next = HashMap::new();
        let mut offset = 0usize;

        loop {
            if offset + size_of_process_info() > buf.len() {
                break;
            }

            // SAFETY: `offset` avanza según `NextEntryOffset`, que el propio
            // kernel garantiza que mantiene cada entrada dentro del buffer.
            let entry = unsafe {
                &*buf
                    .as_ptr()
                    .add(offset)
                    .cast::<SYSTEM_PROCESS_INFORMATION>()
            };

            let pid = entry.UniqueProcessId.0 as usize as u32;
            let times = read_times(&entry.Reserved1);

            let cpu_percent = match self.previous.get(&pid) {
                Some(prev) if elapsed_secs > 0.0 => {
                    let delta_100ns = (times.kernel - prev.kernel) + (times.user - prev.user);
                    let total_100ns = elapsed_secs as f64 * 10_000_000.0 * self.core_count as f64;
                    ((delta_100ns as f64 / total_100ns) * 100.0).max(0.0) as f32
                }
                _ => 0.0,
            };

            // SAFETY: `ImageName` apunta dentro del mismo buffer devuelto por
            // `NtQuerySystemInformation`, válido mientras `buf` viva.
            let name = unsafe { read_image_name(&entry.ImageName) };

            result.push(ProcessInfo {
                pid,
                name,
                cpu_percent,
                working_set_bytes: entry.WorkingSetSize as u64,
            });
            next.insert(pid, times);

            if entry.NextEntryOffset == 0 {
                break;
            }
            offset += entry.NextEntryOffset as usize;
        }

        self.previous = next;
        Arc::from(result)
    }
}

fn size_of_process_info() -> usize {
    std::mem::size_of::<SYSTEM_PROCESS_INFORMATION>()
}

/// Intenta finalizar el proceso con el PID indicado. Es responsabilidad de
/// quien llama haber confirmado la acción con el usuario final — es
/// destructiva e irreversible.
pub fn terminate(pid: u32) -> Result<(), String> {
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, false, pid).map_err(|e| e.to_string())?;
        let result = TerminateProcess(handle, 1).map_err(|e| e.to_string());
        let _ = CloseHandle(handle);
        result
    }
}
