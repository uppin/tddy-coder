//! Hosts announce what they can be deployed to (`#remote-deploy` 2/9).
//!
//! A host lists, per kind its `deploy:` block enables, its booted simulators and its adb devices,
//! or says why a kind cannot be listed on it. A kind the block does not enable is not listed, even
//! with devices attached.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-deploy-targets.md

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;

use tddy_daemon_kernel_config::{DeployConfig, DeployTargetKind};
use tddy_host_service::adb_devices::{AdbCommandLister, AdbDevice, AdbDeviceLister};
use tddy_host_service::deploy_targets::{DeployKindListing, DeployTarget, DeployTargets};
use tddy_host_service::ios_simulators::{BootedSimulator, SimulatorLister};
use tddy_host_service::test_util::{test_service, TEST_TOKEN};
use tddy_rpc::Request;
use tddy_service_interface::proto::host::{
    DeployTargetKind as WireKind, HostService, ListDeployTargetsRequest,
};
use tempfile::TempDir;

/// `adb devices -l` with one running emulator.
const ONE_EMULATOR: &str = "List of devices attached\n\
    emulator-5554          device product:sdk_gphone64_arm64 model:Pixel_8 device:emu64a transport_id:1\n\n";

/// A simulator lister that answers with a fixed list.
struct Simulators(Result<Vec<BootedSimulator>, String>);

impl SimulatorLister for Simulators {
    fn booted(&self) -> Result<Vec<BootedSimulator>, String> {
        self.0.clone()
    }
}

/// An adb lister that answers with a fixed list.
struct AdbDevices(Result<Vec<AdbDevice>, String>);

impl AdbDeviceLister for AdbDevices {
    fn devices(&self) -> Result<Vec<AdbDevice>, String> {
        self.0.clone()
    }
}

fn an_iphone() -> BootedSimulator {
    BootedSimulator {
        udid: "5A1C0DE0-0000-4000-8000-000000000001".to_string(),
        name: "iPhone 16".to_string(),
        runtime: "iOS 18.2".to_string(),
    }
}

fn a_pixel() -> AdbDevice {
    AdbDevice {
        serial: "emulator-5554".to_string(),
        state: "device".to_string(),
        model: Some("Pixel_8".to_string()),
    }
}

fn enabling(ios_simulator: bool, android_emulator: bool) -> DeployConfig {
    DeployConfig {
        ios_simulator,
        android_emulator,
    }
}

/// A host with `config`, one booted iPhone and one running Pixel emulator attached.
fn a_host_with_devices(config: DeployConfig) -> DeployTargets {
    DeployTargets::new(
        config,
        Arc::new(Simulators(Ok(vec![an_iphone()]))),
        Arc::new(AdbDevices(Ok(vec![a_pixel()]))),
    )
}

/// An executable `adb` in `dir` that prints `stdout` for `devices -l`.
fn a_stub_adb(dir: &TempDir, stdout: &str) -> PathBuf {
    let path = dir.path().join("adb");
    std::fs::write(
        &path,
        format!("#!/bin/sh\ncat <<'ADB_OUTPUT'\n{stdout}ADB_OUTPUT\n"),
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn kinds_of(listings: &[DeployKindListing]) -> Vec<DeployTargetKind> {
    listings.iter().map(|listing| listing.kind).collect()
}

#[test]
fn a_host_with_no_deploy_block_offers_no_target() {
    // Given
    let host = a_host_with_devices(DeployConfig::default());

    // When
    let listings = host.list();

    // Then
    assert!(listings.is_empty(), "nothing is offered: {listings:?}");
}

#[test]
fn an_enabled_ios_simulator_kind_lists_each_booted_simulator_as_a_target() {
    // Given
    let host = a_host_with_devices(enabling(true, false));

    // When
    let listings = host.list();

    // Then
    assert_eq!(
        listings,
        vec![DeployKindListing {
            kind: DeployTargetKind::IosSimulator,
            targets: vec![DeployTarget {
                kind: DeployTargetKind::IosSimulator,
                target_id: "5A1C0DE0-0000-4000-8000-000000000001".to_string(),
                label: "iPhone 16 · iOS 18.2".to_string(),
                state: "booted".to_string(),
            }],
            unavailable_reason: None,
        }]
    );
}

#[test]
fn an_enabled_android_kind_lists_each_adb_device_by_serial_and_model() {
    // Given
    let dir = TempDir::new().unwrap();
    let adb = a_stub_adb(&dir, ONE_EMULATOR);
    let host = DeployTargets::new(
        enabling(false, true),
        Arc::new(Simulators(Ok(Vec::new()))),
        Arc::new(AdbCommandLister::new(adb)),
    );

    // When
    let listings = host.list();

    // Then
    assert_eq!(
        listings,
        vec![DeployKindListing {
            kind: DeployTargetKind::AndroidEmulator,
            targets: vec![DeployTarget {
                kind: DeployTargetKind::AndroidEmulator,
                target_id: "emulator-5554".to_string(),
                label: "Pixel_8".to_string(),
                state: "device".to_string(),
            }],
            unavailable_reason: None,
        }]
    );
}

#[test]
fn a_kind_whose_tool_is_missing_is_listed_unavailable_with_the_reason() {
    // Given
    let dir = TempDir::new().unwrap();
    let missing_adb = dir.path().join("no-such-adb");
    let host = DeployTargets::new(
        enabling(false, true),
        Arc::new(Simulators(Ok(Vec::new()))),
        Arc::new(AdbCommandLister::new(missing_adb)),
    );

    // When
    let listings = host.list();

    // Then
    assert_eq!(kinds_of(&listings), vec![DeployTargetKind::AndroidEmulator]);
    assert!(listings[0].targets.is_empty());
    let reason = listings[0]
        .unavailable_reason
        .as_deref()
        .expect("an unlistable kind says why, never an empty list");
    assert!(
        reason.contains("no-such-adb"),
        "the reason names the adb it ran: {reason}"
    );
}

#[test]
fn a_disabled_kind_is_not_listed_even_when_its_devices_exist() {
    // Given
    let host = a_host_with_devices(enabling(false, true));

    // When
    let listings = host.list();

    // Then
    assert_eq!(kinds_of(&listings), vec![DeployTargetKind::AndroidEmulator]);
}

#[tokio::test]
async fn the_host_service_lists_its_deploy_targets() {
    // Given
    let dir = TempDir::new().unwrap();
    let service = test_service(dir.path(), tddy_fs_testing::disk_fs())
        .with_deploy_targets(Arc::new(a_host_with_devices(enabling(true, true))));

    // When
    let response = service
        .list_deploy_targets(Request::direct(ListDeployTargetsRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect("the operator lists this host's targets")
        .into_inner();

    // Then
    let kinds: Vec<i32> = response.kinds.iter().map(|listing| listing.kind).collect();
    assert_eq!(
        kinds,
        vec![
            WireKind::IosSimulator as i32,
            WireKind::AndroidEmulator as i32
        ]
    );
    assert_eq!(response.kinds[1].targets[0].target_id, "emulator-5554");
    assert!(response.kinds[1].unavailable_reason.is_empty());
}
