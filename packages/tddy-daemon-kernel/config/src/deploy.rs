//! `deploy:` — the deployment target kinds this host offers (`#remote-deploy` 2/9).
//!
//! Opt-in: an absent block, and every kind in a present one, offers nothing. A host announces only
//! what its operator enabled, whatever devices happen to be attached.

/// The `deploy:` block.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct DeployConfig {
    /// Booted iOS Simulators on this Mac, listed by `tddy-ios-emulator --list-devices`.
    #[serde(default)]
    pub ios_simulator: bool,
    /// Android emulators and devices `adb devices -l` lists.
    #[serde(default)]
    pub android_emulator: bool,
}

/// A kind of deployment target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeployTargetKind {
    IosSimulator,
    AndroidEmulator,
}

impl DeployConfig {
    /// The kinds this block enables, iOS first.
    pub fn offered_kinds(&self) -> Vec<DeployTargetKind> {
        // TODO(deploy-targets): implement
        todo!("deploy-targets: offered_kinds")
    }
}
