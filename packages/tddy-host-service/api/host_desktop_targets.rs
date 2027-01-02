//! A desktop attached to a host, and the port its store is reached through. Persisting them is the
//! implementation's (`tddy_host_service::host_desktop_targets`).

use serde::{Deserialize, Serialize};

/// A desktop attached to a host.
///
/// Field names are the persisted JSON keys — renaming one drops that column for every already
/// attached desktop, so treat them as a format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostDesktopTarget {
    pub target_id: String,
    pub label: String,
    pub host: String,
    pub port: u16,
    /// Mirrors `screen_sharing.proto`'s `Protocol`. See [`DesktopProtocolId`].
    pub protocol: i32,
    pub username: String,
    /// An X11 display (`:N`) served through a daemon-started x11vnc, in place of `host`:`port`.
    /// Absent for a desktop that is already listening somewhere, and in every file written before
    /// X11 channels existed — so those files still load.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<u32>,
    /// The iOS Simulator udid a [`DesktopProtocolId::IOS_SIMULATOR`] target streams. Absent for
    /// every other protocol, and in every file written before simulators existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
}

/// The `screen_sharing.proto` `Protocol` discriminants, named so a fixture reads as a protocol
/// rather than as a bare integer.
pub struct DesktopProtocolId;

impl DesktopProtocolId {
    pub const VNC: i32 = 1;
    pub const RDP: i32 = 2;
    pub const IOS_SIMULATOR: i32 = 3;
}

/// Stores desktop targets per host, separately from the session-scoped vault.
pub trait HostDesktopTargetStore: Send + Sync {
    /// Targets attached to `daemon_instance_id`.
    ///
    /// Fallible, and deliberately so: a store that cannot be read is not a host with no desktops.
    /// Collapsing the two would show an operator an empty Hosts row for a machine that has
    /// desktops, and make every start against one report "no such target".
    fn list(&self, daemon_instance_id: &str) -> Result<Vec<HostDesktopTarget>, String>;

    /// Attach a target to a host, returning its new id.
    fn add(&self, daemon_instance_id: &str, target: HostDesktopTarget) -> Result<String, String>;
}
