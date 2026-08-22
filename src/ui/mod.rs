use crate::cgroups::CgroupMemoryInfo;
use anyhow::Result;
use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, Gauge, Paragraph},
    Terminal,
};
use std::io;

pub fn run_dashboard() -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    loop {
        let mem = CgroupMemoryInfo::read_from_cgroup_root()?;
        let current_gb = mem.current_bytes as f64 / 1024.0 / 1024.0 / 1024.0;
        let max_gb = mem.max_bytes.unwrap_or(1024 * 1024 * 1024 * 16) as f64 / 1024.0 / 1024.0 / 1024.0;
        let ratio = (current_gb / max_gb).clamp(0.0, 1.0);

        terminal.draw(|f| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(3),
                    Constraint::Length(4),
                    Constraint::Min(6),
                    Constraint::Length(3),
                ])
                .split(f.area());

            let header = Paragraph::new("🛡️ CGROUP-SENTINEL // LINUX CGROUPS v2 & PSI MONITOR")
                .style(Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))
                .block(Block::default().borders(Borders::ALL).title(" STATUS: ACTIVE "));
            f.render_widget(header, chunks[0]);

            let gauge_color = if ratio > 0.85 {
                Color::Red
            } else if ratio > 0.70 {
                Color::Yellow
            } else {
                Color::Cyan
            };

            let gauge = Gauge::default()
                .block(Block::default().borders(Borders::ALL).title(" MEMÓRIA DO CGROUP ROOT "))
                .gauge_style(Style::default().fg(gauge_color))
                .percent((ratio * 100.0) as u16)
                .label(format!("{:.2} GB / {:.2} GB ({:.1}%)", current_gb, max_gb, ratio * 100.0));
            f.render_widget(gauge, chunks[1]);

            let details = format!(
                "• Pressão de Memória (PSI avg10): {:.2}%\n• Eventos OOM Registrados: {}\n• Processos Mortos por OOM: {}\n• Interface do Kernel: /sys/fs/cgroup (v2 unified hierarchy)",
                mem.psi_some_avg10 * 100.0,
                mem.oom_events,
                mem.oom_kill_events
            );
            let details_widget = Paragraph::new(details)
                .style(Style::default().fg(Color::White))
                .block(Block::default().borders(Borders::ALL).title(" TELEMETRIA "));
            f.render_widget(details_widget, chunks[2]);

            let footer = Paragraph::new(" [q / Esc] Sair do Dashboard • Taxa de Atualização: 500ms ")
                .style(Style::default().fg(Color::DarkGray))
                .block(Block::default().borders(Borders::ALL));
            f.render_widget(footer, chunks[3]);
        })?;

        if event::poll(std::time::Duration::from_millis(500))? {
            if let Event::Key(key) = event::read()? {
                if key.code == KeyCode::Char('q') || key.code == KeyCode::Esc {
                    break;
                }
            }
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}
