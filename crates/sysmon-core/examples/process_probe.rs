use std::thread::sleep;
use std::time::Duration;

use sysmon_core::process::ProcessSampler;

fn main() {
    let mut sampler = ProcessSampler::new(1);

    for i in 0..3 {
        let processes = sampler.sample(1.0);
        println!("--- tick {i}: {} procesos ---", processes.len());
        if i > 0 {
            let mut top: Vec<_> = processes.iter().collect();
            top.sort_by(|a, b| b.cpu_percent.partial_cmp(&a.cpu_percent).unwrap());
            for p in top.iter().take(8) {
                println!(
                    "{:>6} {:>6.1}%  {:>8} MB  {}",
                    p.pid,
                    p.cpu_percent,
                    p.working_set_bytes / 1_048_576,
                    p.name
                );
            }
        }
        sleep(Duration::from_secs(1));
    }
}
