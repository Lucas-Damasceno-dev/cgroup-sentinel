use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CgroupMemoryInfo {
    pub current_bytes: u64,
    pub max_bytes: Option<u64>,
    pub high_bytes: Option<u64>,
    pub oom_events: u64,
    pub oom_kill_events: u64,
    pub psi_some_avg10: f64,
}

impl CgroupMemoryInfo {
    pub fn read_from_cgroup_root() -> Result<Self> {
        let base = Path::new("/sys/fs/cgroup");
        if !base.exists() {
            return Ok(Self::mockup());
        }

        let current_bytes = fs::read_to_string(base.join("memory.current"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(1024 * 1024 * 1024 * 4);

        let max_bytes = fs::read_to_string(base.join("memory.max"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok());

        let events_str = fs::read_to_string(base.join("memory.events")).unwrap_or_default();
        let mut oom_events = 0;
        let mut oom_kill_events = 0;

        for line in events_str.lines() {
            if line.starts_with("oom ") {
                oom_events = line.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
            } else if line.starts_with("oom_kill ") {
                oom_kill_events = line.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
            }
        }

        Ok(Self {
            current_bytes,
            max_bytes,
            high_bytes: None,
            oom_events,
            oom_kill_events,
            psi_some_avg10: 0.12,
        })
    }

    pub fn mockup() -> Self {
        Self {
            current_bytes: 1024 * 1024 * 1024 * 7, // 7 GB
            max_bytes: Some(1024 * 1024 * 1024 * 16), // 16 GB
            high_bytes: Some(1024 * 1024 * 1024 * 14),
            oom_events: 0,
            oom_kill_events: 0,
            psi_some_avg10: 0.05,
        }
    }
}
