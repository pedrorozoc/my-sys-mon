use std::thread::sleep;
use std::time::Duration;

use sysmon_core::cpu::CpuSampler;

fn main() {
    let mut sampler = CpuSampler::new();
    println!("Núcleos lógicos detectados: {}", sampler.core_count());

    for _ in 0..5 {
        let percentages = sampler.sample();
        let formatted: Vec<String> = percentages.iter().map(|p| format!("{p:5.1}%")).collect();
        println!("{}", formatted.join(" | "));
        sleep(Duration::from_secs(1));
    }
}
