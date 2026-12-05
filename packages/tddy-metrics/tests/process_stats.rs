//! The process reader answers real values on every platform the daemon runs on.

use tddy_metrics::process_stats::ProcessStats;

#[test]
fn the_process_reports_its_resident_memory_threads_and_descriptors() {
    // Given a test process, which holds at least stdin, stdout and stderr and runs a test thread

    // When
    let now = ProcessStats::sample().expect("this process can be read");

    // Then
    assert!(
        now.resident_bytes > 1024 * 1024 && now.threads >= 1 && now.open_fds >= 3,
        "{now:?}"
    );
}

#[test]
fn cpu_time_does_not_go_backwards() {
    // Given
    let before = ProcessStats::sample().expect("this process can be read");

    // When some CPU work is done
    let spun: u64 = (0..5_000_000u64).fold(0, |acc, i| acc.wrapping_add(i * i));
    let after = ProcessStats::sample().expect("this process can be read");

    // Then
    assert!(
        spun > 0 && after.cpu_seconds >= before.cpu_seconds && after.cpu_seconds > 0.0,
        "{before:?} → {after:?}"
    );
}
