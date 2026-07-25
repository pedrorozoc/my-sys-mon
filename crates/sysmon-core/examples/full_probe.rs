use std::thread::sleep;
use std::time::Duration;

use sysmon_core::Sampler;

fn human_bytes_per_sec(v: f32) -> String {
    if v >= 1_048_576.0 {
        format!("{:.2} MB/s", v / 1_048_576.0)
    } else {
        format!("{:.1} KB/s", v / 1024.0)
    }
}

fn main() {
    let sampler = Sampler::start();

    for _ in 0..12 {
        sleep(Duration::from_secs(1));
        let snap = sampler.latest();

        let avg_cpu = if snap.cpu.per_core_percent.is_empty() {
            0.0
        } else {
            snap.cpu.per_core_percent.iter().sum::<f32>() / snap.cpu.per_core_percent.len() as f32
        };

        println!(
            "CPU avg {:5.1}% ({} núcleos) | Mem {:5.1}% ({} / {} MB) | Disco R:{} W:{} | Red down:{} up:{}",
            avg_cpu,
            snap.cpu.per_core_percent.len(),
            snap.memory.used_percent,
            (snap.memory.total_physical_bytes - snap.memory.available_physical_bytes) / 1_048_576,
            snap.memory.total_physical_bytes / 1_048_576,
            human_bytes_per_sec(snap.disk.read_bytes_per_sec),
            human_bytes_per_sec(snap.disk.write_bytes_per_sec),
            human_bytes_per_sec(snap.network.down_bytes_per_sec),
            human_bytes_per_sec(snap.network.up_bytes_per_sec),
        );
    }
}
