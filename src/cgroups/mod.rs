use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use sysinfo::System;

/// Calculates memory usage ratio without any risk of division by zero, NaN, or infinity.
/// Returns a safe finite float >= 0.0.
pub fn safe_memory_ratio(current_bytes: u64, limit_bytes: u64) -> f64 {
    if limit_bytes == 0 {
        return if current_bytes > 0 { 1.0 } else { 0.0 };
    }
    let ratio = current_bytes as f64 / limit_bytes as f64;
    if ratio.is_nan() || ratio.is_infinite() || ratio < 0.0 {
        0.0
    } else {
        ratio
    }
}

/// Calculates memory usage ratio clamped strictly between 0.0 and 1.0.
/// Immune to NaN assertion failures in standard library clamp.
pub fn safe_memory_ratio_clamped(current_bytes: u64, limit_bytes: u64) -> f64 {
    let ratio = safe_memory_ratio(current_bytes, limit_bytes);
    if ratio > 1.0 {
        1.0
    } else {
        ratio
    }
}

/// Parses avg10 from Linux PSI memory pressure output (`/proc/pressure/memory` or `memory.pressure`).
/// Returns a ratio in [0.0, 1.0]. Example: "avg10=2.50" -> 0.025 (2.50%).
pub fn parse_psi_some_avg10(content: &str) -> f64 {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("some ") {
            for token in trimmed.split_whitespace() {
                if let Some(val_str) = token.strip_prefix("avg10=") {
                    if let Ok(pct) = val_str.parse::<f64>() {
                        if !pct.is_nan() && !pct.is_infinite() && pct >= 0.0 {
                            return (pct / 100.0).clamp(0.0, 1.0);
                        }
                    }
                }
            }
        }
    }
    0.0
}

/// Parses oom and oom_kill event counts from `memory.events`.
pub fn parse_memory_events(content: &str) -> (u64, u64) {
    let mut oom_events = 0;
    let mut oom_kill_events = 0;

    for line in content.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 {
            if parts[0] == "oom" {
                oom_events = parts[1].parse().unwrap_or(0);
            } else if parts[0] == "oom_kill" {
                oom_kill_events = parts[1].parse().unwrap_or(0);
            }
        }
    }

    (oom_events, oom_kill_events)
}

/// Parses `memory.max`. If empty, "max", or unparseable, resolves to `sys_total_bytes`.
pub fn parse_memory_limit(content: &str, sys_total_bytes: u64) -> u64 {
    let trimmed = content.trim();
    if trimmed.is_empty() || trimmed == "max" {
        sys_total_bytes
    } else {
        trimmed.parse::<u64>().unwrap_or(sys_total_bytes)
    }
}

/// Resolves the cgroup v2 directory path for the given `/proc/self/cgroup` content.
/// Verifies whether `memory.current` exists in the target or any parent directory.
pub fn resolve_cgroup_dir(proc_cgroup: &str, base_cgroup: &Path) -> Option<PathBuf> {
    for line in proc_cgroup.lines() {
        let trimmed = line.trim();
        // In cgroups v2, format is 0::<path>
        if let Some(subpath) = trimmed.strip_prefix("0::") {
            let rel = subpath.trim_start_matches('/');
            if rel.is_empty() {
                // Root cgroup
                if base_cgroup.join("memory.current").exists() {
                    return Some(base_cgroup.to_path_buf());
                }
                return None;
            }

            let mut candidate = base_cgroup.join(rel);
            while candidate.starts_with(base_cgroup) && candidate != base_cgroup {
                if candidate.join("memory.current").exists() {
                    return Some(candidate);
                }
                if let Some(parent) = candidate.parent() {
                    candidate = parent.to_path_buf();
                } else {
                    break;
                }
            }

            if base_cgroup.join("memory.current").exists() {
                return Some(base_cgroup.to_path_buf());
            }
        }
    }
    None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CgroupMemoryInfo {
    pub current_bytes: u64,
    pub max_bytes: Option<u64>,
    pub high_bytes: Option<u64>,
    pub oom_events: u64,
    pub oom_kill_events: u64,
    pub psi_some_avg10: f64,
    #[serde(default)]
    pub cgroup_path: String,
    #[serde(default)]
    pub total_system_bytes: u64,
}

impl CgroupMemoryInfo {
    /// Effective memory limit in bytes.
    /// Returns max_bytes if explicitly set, else total physical RAM.
    pub fn effective_limit_bytes(&self) -> u64 {
        self.max_bytes
            .unwrap_or(if self.total_system_bytes > 0 {
                self.total_system_bytes
            } else {
                self.current_bytes
            })
    }

    /// Safe memory usage ratio (current / effective_limit).
    pub fn memory_ratio(&self) -> f64 {
        safe_memory_ratio(self.current_bytes, self.effective_limit_bytes())
    }

    /// Safe clamped memory usage ratio in [0.0, 1.0].
    pub fn memory_ratio_clamped(&self) -> f64 {
        safe_memory_ratio_clamped(self.current_bytes, self.effective_limit_bytes())
    }

    /// Reads real cgroup memory information, falling back gracefully to system-wide RAM metrics.
    pub fn read_from_cgroup_root() -> Result<Self> {
        let mut sys = System::new();
        sys.refresh_memory();
        let total_system_bytes = sys.total_memory();
        let system_used_bytes = sys.used_memory();

        let base_cgroup = Path::new("/sys/fs/cgroup");
        let proc_cgroup = fs::read_to_string("/proc/self/cgroup").unwrap_or_default();
        let target_dir = resolve_cgroup_dir(&proc_cgroup, base_cgroup);

        // Read PSI pressure from cgroup or system-wide /proc/pressure/memory
        let psi_some_avg10 = target_dir
            .as_ref()
            .and_then(|d| fs::read_to_string(d.join("memory.pressure")).ok())
            .or_else(|| fs::read_to_string("/proc/pressure/memory").ok())
            .map(|content| parse_psi_some_avg10(&content))
            .unwrap_or(0.0);

        if let Some(ref cgroup_dir) = target_dir {
            let current_bytes = fs::read_to_string(cgroup_dir.join("memory.current"))
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(system_used_bytes);

            let max_bytes = fs::read_to_string(cgroup_dir.join("memory.max"))
                .ok()
                .map(|s| parse_memory_limit(&s, total_system_bytes))
                .or(Some(total_system_bytes));

            let high_bytes = fs::read_to_string(cgroup_dir.join("memory.high"))
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok());

            let (oom_events, oom_kill_events) = fs::read_to_string(cgroup_dir.join("memory.events"))
                .ok()
                .map(|s| parse_memory_events(&s))
                .unwrap_or((0, 0));

            let cgroup_path = cgroup_dir.to_string_lossy().to_string();

            Ok(Self {
                current_bytes,
                max_bytes,
                high_bytes,
                oom_events,
                oom_kill_events,
                psi_some_avg10,
                cgroup_path,
                total_system_bytes,
            })
        } else {
            // No specific cgroup slice has memory.current (e.g. root cgroup v2)
            // Fall back to accurate system-wide physical memory
            let events_str = fs::read_to_string(base_cgroup.join("memory.events")).unwrap_or_default();
            let (oom_events, oom_kill_events) = parse_memory_events(&events_str);

            Ok(Self {
                current_bytes: system_used_bytes,
                max_bytes: Some(total_system_bytes),
                high_bytes: None,
                oom_events,
                oom_kill_events,
                psi_some_avg10,
                cgroup_path: "/ (System Memory Fallback)".to_string(),
                total_system_bytes,
            })
        }
    }

    pub fn mockup() -> Self {
        Self {
            current_bytes: 1024 * 1024 * 1024 * 7, // 7 GB
            max_bytes: Some(1024 * 1024 * 1024 * 16), // 16 GB
            high_bytes: Some(1024 * 1024 * 1024 * 14),
            oom_events: 0,
            oom_kill_events: 0,
            psi_some_avg10: 0.05,
            cgroup_path: "/mockup.slice".to_string(),
            total_system_bytes: 1024 * 1024 * 1024 * 16,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_safe_memory_ratio_normal() {
        assert!((safe_memory_ratio(50, 100) - 0.5).abs() < f64::EPSILON);
        assert!((safe_memory_ratio_clamped(50, 100) - 0.5).abs() < f64::EPSILON);
    }

    #[test]
    fn test_safe_memory_ratio_zero_limit() {
        assert_eq!(safe_memory_ratio(0, 0), 0.0);
        assert_eq!(safe_memory_ratio_clamped(0, 0), 0.0);
        assert_eq!(safe_memory_ratio(100, 0), 1.0);
        assert_eq!(safe_memory_ratio_clamped(100, 0), 1.0);
    }

    #[test]
    fn test_safe_memory_ratio_overcommit() {
        assert_eq!(safe_memory_ratio(150, 100), 1.5);
        assert_eq!(safe_memory_ratio_clamped(150, 100), 1.0);
    }

    #[test]
    fn test_parse_psi_some_avg10_valid() {
        let raw = "some avg10=2.50 avg60=1.10 avg300=0.50 total=12345\nfull avg10=0.00 avg60=0.00 avg300=0.00 total=0";
        let psi = parse_psi_some_avg10(raw);
        assert!((psi - 0.025).abs() < 1e-6);
    }

    #[test]
    fn test_parse_psi_some_avg10_malformed() {
        assert_eq!(parse_psi_some_avg10(""), 0.0);
        assert_eq!(parse_psi_some_avg10("invalid format\nno psi"), 0.0);
        assert_eq!(parse_psi_some_avg10("some avg10=invalid avg60=1.0"), 0.0);
    }

    #[test]
    fn test_parse_memory_events() {
        let raw = "low 0\nhigh 12\nmax 0\noom 3\noom_kill 2\n";
        let (oom, oom_kill) = parse_memory_events(raw);
        assert_eq!(oom, 3);
        assert_eq!(oom_kill, 2);
    }

    #[test]
    fn test_parse_memory_limit() {
        assert_eq!(parse_memory_limit("max\n", 16000), 16000);
        assert_eq!(parse_memory_limit("", 16000), 16000);
        assert_eq!(parse_memory_limit("8000\n", 16000), 8000);
    }

    #[test]
    fn test_resolve_cgroup_dir_root_and_sub() {
        let base = Path::new("/sys/fs/cgroup");
        let proc_root = "0::/\n";
        let resolved = resolve_cgroup_dir(proc_root, base);
        // /sys/fs/cgroup root doesn't have memory.current
        assert!(resolved.is_none() || resolved.unwrap().join("memory.current").exists());
    }
}
