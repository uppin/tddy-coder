//! `project_home.idle_stop_secs` is retired: main is no longer stopped for idleness, so a config
//! that still carries the key loads, the value is ignored, and the daemon is told to warn about it
//! (`#automations` 1/4).
//!
//! PRD: docs/ft/daemon/project-concept.md § Session idle and active events

use pretty_assertions::assert_eq;
use tddy_daemon_kernel::config::DaemonConfig;

fn a_config(yaml: &str) -> DaemonConfig {
    serde_yaml::from_str(yaml).expect("the daemon config loads")
}

#[test]
fn a_config_with_idle_stop_secs_loads_and_names_the_retired_key() {
    // Given
    let config = a_config(
        r#"
listen:
  web_port: 0
project_home:
  idle_stop_secs: 600
"#,
    );

    // When
    let warnings = config.retired_key_warnings();

    // Then
    assert_eq!(warnings.len(), 1, "one warning: {warnings:?}");
    assert!(
        warnings[0].contains("project_home.idle_stop_secs"),
        "the warning names the key: {}",
        warnings[0]
    );
    assert!(
        warnings[0].contains("automation"),
        "the warning says what replaces it: {}",
        warnings[0]
    );
}

#[test]
fn a_config_with_an_empty_project_home_section_has_no_retired_key_warning() {
    // Given
    let config = a_config(
        r#"
listen:
  web_port: 0
project_home: {}
"#,
    );

    // When
    let warnings = config.retired_key_warnings();

    // Then
    assert_eq!(warnings, Vec::<String>::new());
}

#[test]
fn a_config_without_it_has_no_retired_key_warning() {
    // Given
    let config = a_config(
        r#"
listen:
  web_port: 0
"#,
    );

    // When
    let warnings = config.retired_key_warnings();

    // Then
    assert_eq!(warnings, Vec::<String>::new());
}
