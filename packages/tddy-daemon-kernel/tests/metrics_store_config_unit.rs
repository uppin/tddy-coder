//! `metrics_store:` in daemon.yaml: the resource history is on by default, sampled every minute and
//! kept a week, and a value that would hammer the disk or keep nothing is refused by name.

use tddy_daemon_kernel::config::{DaemonConfig, MetricsStoreConfig};

fn parsed(yaml: &str) -> Result<DaemonConfig, serde_yaml::Error> {
    serde_yaml::from_str(yaml)
}

fn a_daemon_loaded_from(yaml: &str) -> anyhow::Result<DaemonConfig> {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("daemon.yaml");
    std::fs::write(&path, yaml).expect("write daemon.yaml");
    std::fs::write(dir.path().join("users.yaml"), "[]\n").expect("write users.yaml");
    DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path)
}

#[test]
fn metrics_store_defaults_to_enabled_sixty_seconds_seven_days_and_session_processes() {
    // Given a daemon.yaml that does not mention the store
    let config = parsed("listen:\n  web_port: 8899\n").expect("parses");

    // Then
    assert_eq!(
        config.metrics_store,
        MetricsStoreConfig {
            enabled: true,
            sample_interval_secs: 60,
            retention_days: 7,
            session_processes: true,
        }
    );
}

#[test]
fn the_store_can_be_turned_off() {
    // Given
    let config = parsed("metrics_store:\n  enabled: false\n").expect("parses");

    // Then
    assert!(!config.metrics_store.enabled);
}

#[test]
fn session_process_metrics_can_be_turned_off_leaving_the_rest_at_its_defaults() {
    // Given
    let config = parsed("metrics_store:\n  session_processes: false\n").expect("parses");

    // Then
    assert_eq!(
        config.metrics_store,
        MetricsStoreConfig {
            session_processes: false,
            ..MetricsStoreConfig::default()
        }
    );
}

#[test]
fn an_unknown_key_under_metrics_store_is_refused() {
    // Given a typo'd key
    let refused = parsed("metrics_store:\n  retention: 7\n");

    // Then
    assert!(refused.is_err(), "an unknown key must not load");
}

#[test]
fn a_sample_interval_below_ten_seconds_is_refused_by_name() {
    // Given
    let refused = a_daemon_loaded_from("metrics_store:\n  sample_interval_secs: 1\n")
        .expect_err("a sub-floor interval must not load");

    // Then
    let message = format!("{refused:#}");
    assert!(
        message.contains("metrics_store.sample_interval_secs") && message.contains("10"),
        "the refusal must name the field and the floor; got {message}"
    );
}

#[test]
fn a_retention_of_zero_days_is_refused_by_name() {
    // Given
    let refused = a_daemon_loaded_from("metrics_store:\n  retention_days: 0\n")
        .expect_err("keeping nothing must not load");

    // Then
    let message = format!("{refused:#}");
    assert!(
        message.contains("metrics_store.retention_days"),
        "the refusal must name the field; got {message}"
    );
}
