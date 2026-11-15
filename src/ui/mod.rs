use crate::cgroups::CgroupMemoryInfo;
use anyhow::Result;
use crossterm::{
    cursor::Show,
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
use std::panic;

/// RAII Guard that ensures the terminal is properly restored to its original state
/// even on errors, early returns, or panics.
pub struct TerminalGuard {
    active: bool,
}

impl TerminalGuard {
    pub fn enter() -> Result<Self> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        if let Err(e) = execute!(stdout, EnterAlternateScreen) {
            let _ = disable_raw_mode();
            return Err(e.into());
        }

        // Install panic hook to restore terminal if an unexpected panic occurs
        let prev_hook = panic::take_hook();
        panic::set_hook(Box::new(move |panic_info| {
            let mut stdout = io::stdout();
            let _ = execute!(stdout, LeaveAlternateScreen);
            let _ = disable_raw_mode();
            let _ = execute!(stdout, Show);
            prev_hook(panic_info);
        }));

        Ok(Self { active: true })
    }

    pub fn restore(&mut self) {
        if self.active {
            let mut stdout = io::stdout();
            let _ = execute!(stdout, LeaveAlternateScreen);
            let _ = disable_raw_mode();
            let _ = execute!(stdout, Show);
            self.active = false;
        }
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        self.restore();
    }
}

pub fn run_dashboard() -> Result<()> {
    let mut guard = TerminalGuard::enter()?;
    let stdout = io::stdout();
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut current_mem = CgroupMemoryInfo::read_from_cgroup_root()
        .unwrap_or_else(|_| CgroupMemoryInfo::mockup());

    loop {
        let is_degraded = match CgroupMemoryInfo::read_from_cgroup_root() {
            Ok(fresh_mem) => {
                current_mem = fresh_mem;
                false
            }
            Err(_) => true,
        };

        let current_gb = current_mem.current_bytes as f64 / 1024.0 / 1024.0 / 1024.0;
        let max_bytes = current_mem.effective_limit_bytes();
        let max_gb = max_bytes as f64 / 1024.0 / 1024.0 / 1024.0;
        let clamped_ratio = current_mem.memory_ratio_clamped();
        let raw_ratio = current_mem.memory_ratio();

        terminal.draw(|f| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(3),
                    Constraint::Length(4),
                    Constraint::Min(7),
                    Constraint::Length(3),
                ])
                .split(f.area());

            let (status_title, status_color) = if is_degraded {
                (" STATUS: DEGRADED (FALLBACK METRICS) ", Color::Yellow)
            } else {
                (" STATUS: ACTIVE ", Color::Green)
            };

            let header = Paragraph::new("🛡️ CGROUP-SENTINEL // LINUX CGROUPS v2 & PSI MONITOR")
                .style(Style::default().fg(status_color).add_modifier(Modifier::BOLD))
                .block(Block::default().borders(Borders::ALL).title(status_title));
            f.render_widget(header, chunks[0]);

            let gauge_color = if clamped_ratio > 0.85 {
                Color::Red
            } else if clamped_ratio > 0.70 {
                Color::Yellow
            } else {
                Color::Cyan
            };

            let gauge = Gauge::default()
                .block(Block::default().borders(Borders::ALL).title(" MEMÓRIA DO CGROUP "))
                .gauge_style(Style::default().fg(gauge_color))
                .percent((clamped_ratio * 100.0) as u16)
                .label(format!("{:.2} GB / {:.2} GB ({:.1}%)", current_gb, max_gb, raw_ratio * 100.0));
            f.render_widget(gauge, chunks[1]);

            let details = format!(
                "• Cgroup Path: {}\n• Pressão de Memória (PSI avg10): {:.2}%\n• Eventos OOM Registrados: {}\n• Processos Mortos por OOM: {}\n• Limite Físico Total: {:.2} GB",
                current_mem.cgroup_path,
                current_mem.psi_some_avg10 * 100.0,
                current_mem.oom_events,
                current_mem.oom_kill_events,
                current_mem.total_system_bytes as f64 / 1024.0 / 1024.0 / 1024.0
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

        // Fault-tolerant event poll
        match event::poll(std::time::Duration::from_millis(500)) {
            Ok(true) => {
                if let Ok(Event::Key(key)) = event::read() {
                    if key.code == KeyCode::Char('q') || key.code == KeyCode::Esc {
                        break;
                    }
                }
            }
            Ok(false) => {}
            Err(_) => {
                // Transient I/O error on poll - continue loop safely
            }
        }
    }

    // Explicit restoration via guard
    guard.restore();
    terminal.show_cursor()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_terminal_guard_creation_and_drop() {
        // Test that TerminalGuard struct fields and drop semantics compile cleanly
        let mut guard = TerminalGuard { active: true };
        assert!(guard.active);
        guard.restore();
        assert!(!guard.active);
        // Calling restore again should be idempotent
        guard.restore();
        assert!(!guard.active);
    }
}
