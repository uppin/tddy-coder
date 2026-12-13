//! Example launch scripts tddy ships for the environments it knows (#host-launch 1/5).
//! They carry no host name, credential, path or other fact from a real machine; an
//! orchestrator tailors a copy for its host and puts that copy on the roster.

use crate::model::{RosterError, RosterHostKind};

/// The Coder-workspace example: one `tddy-start-session` for a Coder target.
pub const CODER_EXAMPLE: &str = "#!/bin/bash
# tddy example launch script for a Coder workspace (#host-launch 1/5).
# A starting point, not a finished install: copy it onto the roster with
# PutHostLaunchScript, then tailor the marked lines for the workspace.
# Reading the manifest and launching is the orchestrator-tailored part below.
set -euo pipefail

# TAILOR: the Coder workspace this host names, as `coder list` shows it.
CODER_WORKSPACE=\"TAILOR-CODER-WORKSPACE\"
# TAILOR: where the orchestrator's manifest lands on the workspace.
MANIFEST_PATH=\"TAILOR-MANIFEST-PATH\"
# TAILOR: the session command the manifest names.
SESSION_COMMAND=\"TAILOR-SESSION-COMMAND\"

if [[ \"${1:-}\" == \"--probe\" ]]; then
  for tool in bash tmux coder; do
    if ! command -v \"$tool\" >/dev/null 2>&1; then
      echo \"missing: $tool\" >&2
      exit 1
    fi
  done
  if [[ -z \"${HOME:-}\" ]]; then
    echo \"missing: HOME\" >&2
    exit 1
  fi
  if [[ ! -d \"$HOME/.tddy\" ]]; then
    echo \"missing: $HOME/.tddy sessions dir\" >&2
    exit 1
  fi
  echo \"probe ok: Coder workspace launch ready\"
  exit 0
fi

# TAILOR: read the manifest at MANIFEST_PATH and launch SESSION_COMMAND
# on CODER_WORKSPACE, e.g. under tmux so the session outlives this shell.
echo \"tailor this copy first: set CODER_WORKSPACE, MANIFEST_PATH and SESSION_COMMAND\" >&2
exit 2
";

/// The plain-Linux-over-SSH example.
pub const SSH_EXAMPLE: &str = "#!/bin/bash
# tddy example launch script for a plain Linux host over SSH (#host-launch 1/5).
# A starting point, not a finished install: copy it onto the roster with
# PutHostLaunchScript, then tailor the marked lines for the host.
# Reading the manifest and launching is the orchestrator-tailored part below.
set -euo pipefail

# TAILOR: the login user on this host that owns the sessions.
SESSION_USER=\"TAILOR-SESSION-USER\"
# TAILOR: where the orchestrator's manifest lands on this host.
MANIFEST_PATH=\"TAILOR-MANIFEST-PATH\"
# TAILOR: the session command the manifest names.
SESSION_COMMAND=\"TAILOR-SESSION-COMMAND\"

if [[ \"${1:-}\" == \"--probe\" ]]; then
  for tool in bash tmux; do
    if ! command -v \"$tool\" >/dev/null 2>&1; then
      echo \"missing: $tool\" >&2
      exit 1
    fi
  done
  if [[ -z \"${HOME:-}\" ]]; then
    echo \"missing: HOME\" >&2
    exit 1
  fi
  if [[ ! -d \"$HOME/.tddy\" ]]; then
    echo \"missing: $HOME/.tddy sessions dir\" >&2
    exit 1
  fi
  if [[ \"$(id -un)\" != \"$SESSION_USER\" && \"$SESSION_USER\" != \"TAILOR-SESSION-USER\" ]]; then
    echo \"missing: run as $SESSION_USER\" >&2
    exit 1
  fi
  echo \"probe ok: SSH host launch ready\"
  exit 0
fi

# TAILOR: read the manifest at MANIFEST_PATH and launch SESSION_COMMAND
# as SESSION_USER, e.g. under tmux so the session outlives this shell.
echo \"tailor this copy first: set SESSION_USER, MANIFEST_PATH and SESSION_COMMAND\" >&2
exit 2
";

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
