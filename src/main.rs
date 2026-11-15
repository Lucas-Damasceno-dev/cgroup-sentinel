use cgroup_sentinel::{cgroups, ui, watcher};
use clap::{Parser, Subcommand};
use colored::*;

#[derive(Parser)]
#[command(name = "cgroup-sentinel")]
#[command(about = "Linux Cgroups v2 & PSI Memory Watchdog against OOM Killer", version = "0.1.0")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Inicia o dashboard TUI em tempo real
    Dashboard,
    /// Executa o daemon de monitoramento contínuo em background
    Daemon {
        #[arg(short, long, default_value_t = 0.85)]
        threshold: f64,
    },
    /// Exibe o status pontual de memória do cgroup
    Status,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command.unwrap_or(Commands::Status) {
        Commands::Dashboard => {
            ui::run_dashboard()?;
        }
        Commands::Daemon { threshold } => {
            let watcher = watcher::MemoryWatcher::new(threshold)?;
            watcher.run_daemon()?;
        }
        Commands::Status => {
            let mem = cgroups::CgroupMemoryInfo::read_from_cgroup_root()?;
            let current_gb = mem.current_bytes as f64 / 1024.0 / 1024.0 / 1024.0;
            let max_bytes = mem.effective_limit_bytes();
            let max_gb = max_bytes as f64 / 1024.0 / 1024.0 / 1024.0;
            let ratio = mem.memory_ratio();

            println!("{}", "🛡️ CGROUP-SENTINEL STATUS".bold().green());
            println!("Cgroup: {}", mem.cgroup_path.cyan());
            println!(
                "Consumo Atual: {} GB / {} GB ({:.1}%)",
                format!("{:.2}", current_gb).bold().cyan(),
                format!("{:.2}", max_gb).white(),
                ratio * 100.0
            );
            println!("OOM Events: {}", mem.oom_events.to_string().yellow());
            println!("OOM Kill Events: {}", mem.oom_kill_events.to_string().red());
            println!("PSI Pressure: {:.2}%", mem.psi_some_avg10 * 100.0);
        }
    }

    Ok(())
}
