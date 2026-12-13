//! Example launch scripts tddy ships for the environments it knows (#host-launch 1/5).
//! They carry no host name, token, path or other fact from a real machine; an
//! orchestrator tailors a copy for its host and puts that copy on the roster.

use crate::model::{RosterError, RosterHostKind};

/// The Coder-workspace example: one `tddy-start-session` for a Coder target.
pub const CODER_EXAMPLE: &str = "#!/bin/bash\n# TODO(n1): example body is written with the implementation\n";

/// The plain-Linux-over-SSH example.
pub const SSH_EXAMPLE: &str = "#!/bin/bash\n# TODO(n1): example body is written with the implementation\n";

/// The example launch script for a host of `kind`; daemon and VM hosts have none, and
/// that is an error rather than a guessed script.
pub fn example_launch_script(kind: RosterHostKind) -> Result<&'static str, RosterError> {
    match kind {
        RosterHostKind::Coder => Ok(CODER_EXAMPLE),
        RosterHostKind::Ssh => Ok(SSH_EXAMPLE),
        RosterHostKind::Daemon | RosterHostKind::Vm => {
            Err(RosterError::Source(format!(
                "no example launch script for a {kind:?} host"
            )))
        }
    }
}
