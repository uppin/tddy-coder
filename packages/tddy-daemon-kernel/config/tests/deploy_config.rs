//! The `deploy:` block (`#remote-deploy` 2/9): opt-in, every kind off unless enabled.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-deploy-targets.md

use tddy_daemon_kernel_config::{DaemonConfig, DeployConfig, DeployTargetKind};

fn a_config(yaml: &str) -> DaemonConfig {
    serde_yaml::from_str(yaml).expect("the config parses")
}

#[test]
fn a_deploy_block_parses_and_every_kind_defaults_off() {
    // Given
    let config = a_config("deploy: {}\n");

    // When
    let deploy = config.deploy.expect("the block is read");

    // Then
    assert_eq!(deploy, DeployConfig::default());
    assert!(deploy.offered_kinds().is_empty());
}

#[test]
fn a_config_without_a_deploy_block_offers_nothing() {
    assert!(a_config("{}\n").deploy.is_none());
}

#[test]
fn offered_kinds_lists_the_enabled_kinds_ios_first() {
    // Given
    let deploy = a_config("deploy:\n  android_emulator: true\n  ios_simulator: true\n")
        .deploy
        .expect("the block is read");

    // Then
    assert_eq!(
        deploy.offered_kinds(),
        vec![
            DeployTargetKind::IosSimulator,
            DeployTargetKind::AndroidEmulator
        ]
    );
}

#[test]
fn an_unknown_deploy_key_is_refused() {
    let parsed: Result<DaemonConfig, _> = serde_yaml::from_str("deploy:\n  toaster: true\n");
    assert!(
        parsed.is_err(),
        "a misspelt kind must not silently offer nothing"
    );
}
