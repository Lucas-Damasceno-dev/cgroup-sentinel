use crate::cgroups::CgroupMemoryInfo;
use anyhow::{bail, Result};
use colored::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

/// Normalizes and validates the memory alert threshold.
/// Accepts either fraction (0.0 < x <= 1.0) or percentage (1.0 < x <= 100.0).
/// Rejects negative values, zero, > 100.0, NaN, and Infinity.
pub fn normalize_threshold(raw: f64) -> Result<f64> {
    if raw.is_nan() || raw.is_infinite() {
        bail!("Limiar inválido: valor numérico inválido (NaN ou Infinito)");
    }
    if raw <= 0.0 {
        bail!(
            "Limiar inválido: valor deve ser estritamente maior que 0.0 (recebido: {})",
            raw
        );
    }
    if raw > 100.0 {
        bail!(
            "Limiar inválido: valor não pode exceder 100.0% (recebido: {})",
            raw
        );
    }

    if raw <= 1.0 {
        Ok(raw)
    } else {
        Ok(raw / 100.0)
    }
}

pub struct MemoryWatcher {
    pub threshold_percentage: f64,
}

impl MemoryWatcher {
    pub fn new(raw_threshold: f64) -> Result<Self> {
        let normalized = normalize_threshold(raw_threshold)?;
        Ok(Self {
            threshold_percentage: normalized,
        })
    }

    pub fn run_daemon(&self) -> Result<()> {
        let term_signal = Arc::new(AtomicBool::new(false));
        signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&term_signal))?;
        signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&term_signal))?;

        println!("{}", "🛡️ CGROUP-SENTINEL // LINUX OOM PREVENTION DAEMON".bold().green());
        println!("{}", "==================================================".dimmed());
        println!(
            "Limiar de Alerta: {:.1}%",
            self.threshold_percentage * 100.0
        );
        println!("Monitorando cgroups v2 e PSI em loop contínuo (Ctrl+C para encerrar)...");
        println!("{}", "--------------------------------------------------".dimmed());

        while !term_signal.load(Ordering::Relaxed) {
            match CgroupMemoryInfo::read_from_cgroup_root() {
                Ok(mem) => {
                    let current_gb = mem.current_bytes as f64 / 1024.0 / 1024.0 / 1024.0;
                    let max_bytes = mem.effective_limit_bytes();
                    let max_gb = max_bytes as f64 / 1024.0 / 1024.0 / 1024.0;
                    let ratio = mem.memory_ratio();

                    if ratio >= self.threshold_percentage {
                        println!(
                            "{} Consumo de memória em {:.1}% ({:.2}GB / {:.2}GB). Alerta preventivo acionado! [PSI: {:.2}%]",
                            "⚠️ [AVISO]".yellow().bold(),
                            ratio * 100.0,
                            current_gb,
                            max_gb,
                            mem.psi_some_avg10 * 100.0
                        );
                    }
                }
                Err(err) => {
                    eprintln!(
                        "{} Falha transitória ao ler métricas do cgroup: {}",
                        "⚠️ [WARN]".yellow(),
                        err
                    );
                }
            }

            // Sleep in small increments to allow immediate graceful shutdown on SIGINT/SIGTERM
            for _ in 0..30 {
                if term_signal.load(Ordering::Relaxed) {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }

        println!("\n{}", "🛑 Daemon cgroup-sentinel encerrado graciosamente.".bold().cyan());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_threshold_fraction() {
        assert_eq!(normalize_threshold(0.85).unwrap(), 0.85);
        assert_eq!(normalize_threshold(0.50).unwrap(), 0.50);
        assert_eq!(normalize_threshold(1.0).unwrap(), 1.0);
    }

    #[test]
    fn test_normalize_threshold_percentage() {
        assert_eq!(normalize_threshold(85.0).unwrap(), 0.85);
        assert_eq!(normalize_threshold(50.0).unwrap(), 0.50);
        assert_eq!(normalize_threshold(100.0).unwrap(), 1.0);
    }

    #[test]
    fn test_normalize_threshold_invalid() {
        assert!(normalize_threshold(0.0).is_err());
        assert!(normalize_threshold(-0.1).is_err());
        assert!(normalize_threshold(105.0).is_err());
        assert!(normalize_threshold(f64::NAN).is_err());
        assert!(normalize_threshold(f64::INFINITY).is_err());
    }

    #[test]
    fn test_memory_watcher_new() {
        let watcher = MemoryWatcher::new(85.0).unwrap();
        assert_eq!(watcher.threshold_percentage, 0.85);

        let watcher2 = MemoryWatcher::new(0.85).unwrap();
        assert_eq!(watcher2.threshold_percentage, 0.85);

        assert!(MemoryWatcher::new(0.0).is_err());
    }
}
