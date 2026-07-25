use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use arc_swap::ArcSwap;

use crate::cpu::CpuSampler;
use crate::disk::DiskSampler;
use crate::memory::query_memory;
use crate::network::NetworkSampler;
use crate::process::ProcessSampler;
use crate::snapshot::{History, SystemSnapshot};

const TICK: Duration = Duration::from_millis(1000);

/// Arranca el hilo de muestreo en segundo plano y devuelve un handle desde
/// el que se puede leer siempre la última `SystemSnapshot` sin bloquear al
/// hilo que la produce (lectores lock-free vía `ArcSwap`).
pub struct Sampler {
    latest: Arc<ArcSwap<SystemSnapshot>>,
    _thread: JoinHandle<()>,
}

impl Sampler {
    pub fn start() -> Self {
        let latest = Arc::new(ArcSwap::from_pointee(SystemSnapshot::default()));
        let latest_writer = Arc::clone(&latest);

        let thread = thread::spawn(move || run(latest_writer));

        Self {
            latest,
            _thread: thread,
        }
    }

    /// Snapshot más reciente publicado por el hilo de muestreo.
    pub fn latest(&self) -> Arc<SystemSnapshot> {
        self.latest.load_full()
    }
}

fn run(latest: Arc<ArcSwap<SystemSnapshot>>) {
    let mut cpu_sampler = CpuSampler::new();
    let mut network_sampler = NetworkSampler::new();
    let mut process_sampler = ProcessSampler::new(cpu_sampler.core_count());

    // PdhOpenQueryW/PdhAddEnglishCounterW pueden tardar varios segundos la
    // primera vez que se resuelven contadores en la sesión. Se inicializan
    // en un hilo aparte para no retrasar el resto de métricas, que sí están
    // disponibles de inmediato.
    let mut disk_setup: Option<JoinHandle<Option<DiskSampler>>> = Some(thread::spawn(DiskSampler::new));
    let mut disk_sampler: Option<DiskSampler> = None;

    let mut snapshot = SystemSnapshot::default();
    snapshot.cpu.per_core_history = (0..cpu_sampler.core_count())
        .map(|_| History::default())
        .collect();

    let mut last_tick = Instant::now();

    loop {
        let now = Instant::now();
        let elapsed_secs = now.duration_since(last_tick).as_secs_f32();
        last_tick = now;

        // CPU
        let per_core_percent = cpu_sampler.sample();
        if snapshot.cpu.per_core_history.len() != per_core_percent.len() {
            snapshot.cpu.per_core_history = (0..per_core_percent.len())
                .map(|_| History::default())
                .collect();
        }
        for (history, &value) in snapshot
            .cpu
            .per_core_history
            .iter_mut()
            .zip(per_core_percent.iter())
        {
            history.push(value);
        }
        snapshot.cpu.per_core_percent = per_core_percent;

        // Memoria
        if let Some(mem) = query_memory() {
            snapshot.memory.total_physical_bytes = mem.total_physical_bytes;
            snapshot.memory.available_physical_bytes = mem.available_physical_bytes;
            snapshot.memory.used_percent = mem.used_percent;
            snapshot.memory.commit_total_bytes = mem.commit_total_bytes;
            snapshot.memory.commit_limit_bytes = mem.commit_limit_bytes;
            snapshot.memory.cached_bytes = mem.cached_bytes;
            snapshot.memory.used_percent_history.push(mem.used_percent);
        }

        // Disco
        if let Some(handle) = &disk_setup {
            if handle.is_finished() {
                let handle = disk_setup.take().expect("checked is_some above");
                disk_sampler = handle.join().unwrap_or(None);
            }
        }
        if let Some(disk_sampler) = disk_sampler.as_ref() {
            let (read, write) = disk_sampler.sample();
            snapshot.disk.read_bytes_per_sec = read;
            snapshot.disk.write_bytes_per_sec = write;
            snapshot.disk.read_history.push(read);
            snapshot.disk.write_history.push(write);
        }

        // Red
        let (down, up) = network_sampler.sample(elapsed_secs);
        snapshot.network.down_bytes_per_sec = down;
        snapshot.network.up_bytes_per_sec = up;
        snapshot.network.down_history.push(down);
        snapshot.network.up_history.push(up);

        // Procesos
        snapshot.processes = process_sampler.sample(elapsed_secs);

        latest.store(Arc::new(snapshot.clone()));

        let sleep_for = TICK.saturating_sub(Instant::now().duration_since(now));
        if !sleep_for.is_zero() {
            thread::sleep(sleep_for);
        }
    }
}
