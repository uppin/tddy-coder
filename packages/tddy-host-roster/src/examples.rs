//! Which shipped example launch script a host of a given kind gets (#host-launch 1/5). The
//! scripts themselves are in `tddy-host-roster-scripts`.

use tddy_host_roster_api::api::roster_values::{RosterError, RosterHostKind};
use tddy_host_roster_scripts::{CODER_EXAMPLE, SSH_EXAMPLE};

/// The example launch script for a host of `kind`; daemon and VM hosts have none, and
/// that is an error rather than a guessed script.
pub fn example_launch_script(kind: RosterHostKind) -> Result<&'static str, RosterError> {
    match kind {
        RosterHostKind::Coder => Ok(CODER_EXAMPLE),
        RosterHostKind::Ssh => Ok(SSH_EXAMPLE),
        RosterHostKind::Daemon | RosterHostKind::Vm => Err(RosterError::Source(format!(
            "no example launch script for a {kind:?} host"
        ))),
    }
}
