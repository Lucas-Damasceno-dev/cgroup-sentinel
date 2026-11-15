use cgroup_sentinel::cgroups::{
    parse_memory_events, parse_memory_limit, parse_psi_some_avg10, safe_memory_ratio,
    safe_memory_ratio_clamped, CgroupMemoryInfo,
};
use cgroup_sentinel::watcher::{normalize_threshold, MemoryWatcher};

#[test]
fn test_nan_and_zero_division_adversarial() {
    // Vetor 4: Divisão por Zero e NaN Crash em clamp
    // 0 / 0 scenario
    assert_eq!(safe_memory_ratio(0, 0), 0.0);
    assert_eq!(safe_memory_ratio_clamped(0, 0), 0.0);

    // Non-zero current with zero limit
    assert_eq!(safe_memory_ratio(1024, 0), 1.0);
    assert_eq!(safe_memory_ratio_clamped(1024, 0), 1.0);

    // Extreme boundaries
    assert_eq!(safe_memory_ratio(u64::MAX, u64::MAX), 1.0);
    assert_eq!(safe_memory_ratio_clamped(u64::MAX, 1), 1.0);
    assert_eq!(safe_memory_ratio(u64::MAX, 0), 1.0);
    assert_eq!(safe_memory_ratio(0, u64::MAX), 0.0);

    // Ensure ratio clamped never panics
    for limit in [0, 1, 100, 1024 * 1024, u64::MAX] {
        for current in [0, 1, 50, 100, 200, u64::MAX] {
            let r = safe_memory_ratio(current, limit);
            let rc = safe_memory_ratio_clamped(current, limit);
            assert!(!r.is_nan(), "r should not be NaN for {} / {}", current, limit);
            assert!(!rc.is_nan(), "rc should not be NaN for {} / {}", current, limit);
            assert!(rc >= 0.0 && rc <= 1.0, "rc must be clamped in [0.0, 1.0]");
        }
    }
}

#[test]
fn test_psi_pressure_parser_adversarial() {
    // Vetor 2: Ghost Metrics & PSI Parsing Real
    let standard = "some avg10=4.25 avg60=2.10 avg300=0.85 total=9999\nfull avg10=1.10 avg60=0.50 avg300=0.10 total=123";
    let psi = parse_psi_some_avg10(standard);
    assert!((psi - 0.0425).abs() < 1e-6);

    // Zero pressure
    let zero = "some avg10=0.00 avg60=0.00 avg300=0.00 total=0";
    assert_eq!(parse_psi_some_avg10(zero), 0.0);

    // Full 100% stall
    let max_stall = "some avg10=100.00 avg60=100.00 avg300=100.00 total=99999";
    assert_eq!(parse_psi_some_avg10(max_stall), 1.0);

    // Adversarial inputs
    assert_eq!(parse_psi_some_avg10(""), 0.0);
    assert_eq!(parse_psi_some_avg10("gibberish\nno\nlines\nvalid"), 0.0);
    assert_eq!(parse_psi_some_avg10("some avg10=NaN avg60=0.00"), 0.0);
    assert_eq!(parse_psi_some_avg10("some avg10=-5.00 avg60=0.00"), 0.0);
    assert_eq!(parse_psi_some_avg10("some avg10=9999.0 avg60=0.00"), 1.0);
    assert_eq!(parse_psi_some_avg10("full avg10=10.00 avg60=5.00"), 0.0); // Only "some" should match
}

#[test]
fn test_memory_events_parser_adversarial() {
    let raw = "low 10\nhigh 20\nmax 5\noom 7\noom_kill 4\n";
    let (oom, kill) = parse_memory_events(raw);
    assert_eq!(oom, 7);
    assert_eq!(kill, 4);

    // Empty or malformed
    assert_eq!(parse_memory_events(""), (0, 0));
    assert_eq!(parse_memory_events("oom abc\noom_kill xyz"), (0, 0));
    assert_eq!(parse_memory_events("oom\noom_kill"), (0, 0));
}

#[test]
fn test_threshold_normalization_adversarial() {
    // Vetor 3: Gap de Validação do Limiar
    // Fractions (0.0 < x <= 1.0)
    assert_eq!(normalize_threshold(0.85).unwrap(), 0.85);
    assert_eq!(normalize_threshold(0.01).unwrap(), 0.01);
    assert_eq!(normalize_threshold(1.0).unwrap(), 1.0);

    // Percentages (1.0 < x <= 100.0)
    assert_eq!(normalize_threshold(85.0).unwrap(), 0.85);
    assert_eq!(normalize_threshold(50.0).unwrap(), 0.50);
    assert_eq!(normalize_threshold(100.0).unwrap(), 1.0);
    assert!((normalize_threshold(1.5).unwrap() - 0.015).abs() < 1e-6);

    // Invalid bounds and NaN
    assert!(normalize_threshold(0.0).is_err());
    assert!(normalize_threshold(-0.01).is_err());
    assert!(normalize_threshold(-85.0).is_err());
    assert!(normalize_threshold(100.01).is_err());
    assert!(normalize_threshold(150.0).is_err());
    assert!(normalize_threshold(f64::NAN).is_err());
    assert!(normalize_threshold(f64::INFINITY).is_err());
    assert!(normalize_threshold(f64::NEG_INFINITY).is_err());

    // Watcher construction
    assert!(MemoryWatcher::new(85.0).is_ok());
    assert!(MemoryWatcher::new(0.85).is_ok());
    assert!(MemoryWatcher::new(0.0).is_err());
    assert!(MemoryWatcher::new(105.0).is_err());
}

#[test]
fn test_memory_limit_parsing_adversarial() {
    let sys_ram = 16 * 1024 * 1024 * 1024; // 16 GB
    assert_eq!(parse_memory_limit("max\n", sys_ram), sys_ram);
    assert_eq!(parse_memory_limit("max", sys_ram), sys_ram);
    assert_eq!(parse_memory_limit("", sys_ram), sys_ram);
    assert_eq!(parse_memory_limit("invalid", sys_ram), sys_ram);
    assert_eq!(parse_memory_limit("8589934592\n", sys_ram), 8589934592);
}

#[test]
fn test_cgroup_memory_info_logic() {
    let mut info = CgroupMemoryInfo::mockup();
    assert_eq!(info.effective_limit_bytes(), 1024 * 1024 * 1024 * 16);
    assert!((info.memory_ratio() - 7.0 / 16.0).abs() < 1e-6);

    info.max_bytes = None;
    info.total_system_bytes = 1024 * 1024 * 1024 * 32;
    assert_eq!(info.effective_limit_bytes(), 1024 * 1024 * 1024 * 32);

    info.max_bytes = None;
    info.total_system_bytes = 0;
    assert_eq!(info.effective_limit_bytes(), info.current_bytes);
}

#[test]
fn test_real_environment_cgroup_read() {
    let mem = CgroupMemoryInfo::read_from_cgroup_root().expect("Failed to read cgroup memory info");
    assert!(mem.current_bytes > 0, "current_bytes must be > 0");
    assert!(mem.effective_limit_bytes() > 0, "effective_limit_bytes must be > 0");
    let ratio = mem.memory_ratio();
    assert!(!ratio.is_nan());
    assert!(ratio >= 0.0);
    assert!(!mem.cgroup_path.is_empty());
}
