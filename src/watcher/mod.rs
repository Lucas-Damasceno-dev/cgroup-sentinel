use crate::cgroups::CgroupMemoryInfo;
use colored::*;
use std::thread;
use std::time::Duration;

pub struct MemoryWatcher {
    pub threshold_percentage: f64,
}

impl MemoryWatcher {
    pub fn new(threshold_percentage: f64) -> Self {
        Self { threshold_percentage }
    }

    pub fn run_daemon(&self) -> anyhow::Result<()> {
        println!("{}", "🛡️ CGROUP-SENTINEL // LINUX OOM PREVENTION DAEMON".bold().green());
        println!("{}", "==================================================".dimmed());
        println!("Limiar de Alerta: {}%", (self.threshold_percentage * 100.0).to_string().yellow().bold());
        println!("Monitorando /sys/fs/cgroup/memory.events em loop contínuo...");
        println!("{}", "--------------------------------------------------".dimmed());

        loop {
            let mem = CgroupMemoryInfo::read_from_cgroup_root()?;
            let current_gb = mem.current_bytes as f64 / 1024.0 / 1024.0 / 1024.0;
            let max_gb = mem.max_bytes.unwrap_or(1024 * 1024 * 1024 * 16) as f64 / 1024.0 / 1024.0 / 1024.0;
            let ratio = current_gb / max_gb;

            if ratio >= self.threshold_percentage {
                println!(
                    "{} Consumo de memória em {:.1}% ({:.2}GB / {:.2}GB). Alerta preventivo acionado!",
                    "⚠️ [AVISO]".yellow().bold(),
                    ratio * 100.0,
                    current_gb,
                    max_gb
                );
            }

            thread::sleep(Duration::from_secs(3));
        }
    }
}
