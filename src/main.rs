mod cgroups;
mod ui;
mod watcher;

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
            let watcher = watcher::MemoryWatcher::new(threshold);
            watcher.run_daemon()?;
        }
        Commands::Status => {
            let mem = cgroups::CgroupMemoryInfo::read_from_cgroup_root()?;
            let current_gb = mem.current_bytes as f64 / 1024.0 / 1024.0 / 1024.0;
            let max_gb = mem.max_bytes.unwrap_or(1024 * 1024 * 1024 * 16) as f64 / 1024.0 / 1024.0 / 1024.0;

            println!("{}", "🛡️ CGROUP-SENTINEL STATUS".bold().green());
            println!("Consumo Atual: {} GB / {} GB", format!("{:.2}", current_gb).bold().cyan(), format!("{:.2}", max_gb).white());
            println!("OOM Events: {}", mem.oom_events.to_string().yellow());
            println!("PSI Pressure: {:.2}%", mem.psi_some_avg10 * 100.0);
        }
    }

    Ok(())
}
