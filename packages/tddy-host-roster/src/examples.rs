//! Example launch scripts tddy ships for the environments it knows (#host-launch 1/5).
//! They carry no host name, credential, path or other fact from a real machine; an
//! orchestrator tailors a copy for its host and puts that copy on the roster.

use crate::model::{RosterError, RosterHostKind};

/// The Coder-workspace example: one `tddy-start-session` for a Coder target.
pub const CODER_EXAMPLE: &str = "#!/bin/bash
# tddy example launch script for a Coder workspace (#host-launch 5/5).
# A starting point, not a finished install: copy it onto the roster with
# PutHostLaunchScript, then tailor the marked lines for the workspace.
# It serves node 3's one call: the daemon sends one framed manifest on stdin,
# this script places its files, installs its worktree set executable and
# byte-exact into <worktree>/.tddy/bin before the agent starts, and prints the
# result JSON line the daemon records. A repository with no cached worktree
# set arrives with an empty set, and the start is exactly node 3's.
set -euo pipefail

# TAILOR: the Coder workspace this copy is installed on, as `coder list` shows it.
# The run path below needs no workspace-specific step; keep the name accurate so a
# later tailoring (a tmux server shared across workspaces, a workspace-scoped log)
# has the identity at hand.
CODER_WORKSPACE=\"TAILOR-CODER-WORKSPACE\"

if [[ \"${1:-}\" == \"--probe\" ]]; then
  for tool in bash tmux python3 base64 coder; do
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

# A resume relaunches through the same one call; a tailored copy that reattaches
# to the living tmux session instead branches here.
if [[ \"${1:-}\" == \"--resume\" ]]; then
  shift
fi

# The framed manifest off stdin: a `TDDY-MANIFEST <json-bytes> <base64-bytes>`
# line, the base64 body, and a `TDDY-MANIFEST-END` line. A pty may rewrite
# newlines, so carriage returns are stripped before the body is decoded.
{
  IFS=' ' read -r tag json_len body_len || tag=\"\"
  json_len=${json_len%$'\\r'}
  body_len=${body_len%$'\\r'}
  manifest_body=\"\"
  manifest_ended=0
  while IFS= read -r line; do
    case \"$line\" in
      *TDDY-MANIFEST-END*) manifest_ended=1; break ;;
    esac
    manifest_body=\"$manifest_body$line\"
  done
}
[ \"$tag\" = \"TDDY-MANIFEST\" ] || { echo \"no framed manifest on stdin\" >&2; exit 1; }
[ \"$manifest_ended\" = \"1\" ] || { echo \"the framed manifest never ended\" >&2; exit 1; }
case \"$json_len\" in ''|*[!0-9]*) echo \"the framed manifest names no JSON length\" >&2; exit 1 ;; esac
case \"$body_len\" in ''|*[!0-9]*) echo \"the framed manifest names no body length\" >&2; exit 1 ;; esac
[ \"${#manifest_body}\" -eq \"$body_len\" ] || { echo \"the framed manifest's body holds ${#manifest_body} base64 bytes, not the $body_len its header names\" >&2; exit 1; }

scratch=$(mktemp -d)
trap 'rm -rf \"$scratch\"' EXIT
manifest_json=\"$scratch/manifest.json\"
manifest_env=\"$scratch/env.sh\"
printf '%s' \"$manifest_body\" | tr -d '\\r' | base64 -d > \"$manifest_json\"
json_bytes=$(wc -c < \"$manifest_json\" | tr -d ' ')
[ \"$json_bytes\" -eq \"$json_len\" ] || { echo \"the framed manifest holds $json_bytes JSON bytes, not the $json_len its header names\" >&2; exit 1; }

# The manifest's files land where they name - under the worktree, or absolute on the
# target (the session pointer and its wrapper) - honoring `executable` with 0755, and
# its worktree set lands executable
# in <worktree>/.tddy/bin, and its environment and agent argv come back as a
# sourced env file — python3 parses the JSON, bash owns the launch.
manifest_meta=$(python3 - \"$manifest_json\" \"$manifest_env\" <<'PYEOF'
import json, os, re, shlex, sys

manifest_path, env_out = sys.argv[1], sys.argv[2]
with open(manifest_path, \"rb\") as handle:
    manifest = json.loads(handle.read().decode(\"utf-8\"))

work = manifest[\"worktree_path\"]
os.makedirs(work, exist_ok=True)

for entry in manifest.get(\"files\", []):
    path = entry[\"path\"]
    target = path if os.path.isabs(path) else os.path.join(work, path)
    parent = os.path.dirname(target)
    if parent:
        os.makedirs(parent, exist_ok=True)
    with open(target, \"wb\") as handle:
        handle.write(entry[\"contents\"].encode(\"utf-8\"))
    os.chmod(target, 0o755 if entry.get(\"executable\") else 0o644)

bin_dir = os.path.join(work, \".tddy\", \"bin\")
os.makedirs(bin_dir, exist_ok=True)
for entry in manifest.get(\"worktree_scripts\", []):
    target = os.path.join(bin_dir, os.path.basename(entry[\"path\"]))
    with open(target, \"wb\") as handle:
        handle.write(entry[\"contents\"].encode(\"utf-8\"))
    os.chmod(target, 0o755)

name = re.compile(r\"[A-Za-z_][A-Za-z0-9_]*\\Z\")
with open(env_out, \"w\") as handle:
    for key, value in manifest.get(\"environment\", {}).items():
        if name.match(key):
            handle.write(\"export %s=%s\\n\" % (key, shlex.quote(value)))
        else:
            sys.stderr.write(\"ignoring an environment name the shell cannot carry: %r\\n\" % (key,))
    handle.write(\"set -- %s\\n\" % \" \".join(shlex.quote(arg) for arg in manifest.get(\"agent_argv\", [])))

sys.stdout.write(\"%s\\n%s\\n\" % (manifest[\"session_id\"], work))
PYEOF
)
session_id=$(printf '%s' \"$manifest_meta\" | sed -n '1p')
worktree=$(printf '%s' \"$manifest_meta\" | sed -n '2p')
[ -n \"$session_id\" ] || { echo \"the manifest names no session\" >&2; exit 1; }
[ -n \"$worktree\" ] || { echo \"the manifest names no worktree\" >&2; exit 1; }

# shellcheck disable=SC1090
set -a; source \"$manifest_env\"; set +a
[ \"$#\" -gt 0 ] || { echo \"the manifest names no agent to start\" >&2; exit 1; }

# The agent finds the worktree's scripts first, then the host-wide ones, then
# the inherited path — the order `target_agent_path` names on the daemon side.
case \":$PATH:\" in
  *\":$HOME/.tddy/bin:\"*) ;;
  *) PATH=\"$HOME/.tddy/bin:$PATH\" ;;
esac
case \":$PATH:\" in
  *\":$worktree/.tddy/bin:\"*) ;;
  *) PATH=\"$worktree/.tddy/bin:$PATH\" ;;
esac
export PATH

# TAILOR: the tmux session holding the agent; a tmux server shared across hosts
# wants the host in the name. Dots and colons are out: tmux reads them as
# window and pane separators.
tmux_session=\"tddy-${session_id//[.:]/-}\"
agent_pid=$(tmux new-session -d -s \"$tmux_session\" -c \"$worktree\" -P -F '#{pane_pid}' \"$@\")
case \"$agent_pid\" in ''|*[!0-9]*) agent_pid_json=\"null\" ;; *) agent_pid_json=\"$agent_pid\" ;; esac
printf '{\"tmux_session\":\"%s\",\"agent_pid\":%s}\\n' \"$tmux_session\" \"$agent_pid_json\"
";

/// The plain-Linux-over-SSH example.
pub const SSH_EXAMPLE: &str = "#!/bin/bash
# tddy example launch script for a plain Linux host over SSH (#host-launch 5/5).
# A starting point, not a finished install: copy it onto the roster with
# PutHostLaunchScript, then tailor the marked lines for the host.
# It serves node 3's one call: the daemon sends one framed manifest on stdin,
# this script places its files, installs its worktree set executable and
# byte-exact into <worktree>/.tddy/bin before the agent starts, and prints the
# result JSON line the daemon records. A repository with no cached worktree
# set arrives with an empty set, and the start is exactly node 3's.
set -euo pipefail

# TAILOR: the login user on this host that owns the sessions.
SESSION_USER=\"TAILOR-SESSION-USER\"

if [[ \"${1:-}\" == \"--probe\" ]]; then
  for tool in bash tmux python3 base64; do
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

# A resume relaunches through the same one call; a tailored copy that reattaches
# to the living tmux session instead branches here.
if [[ \"${1:-}\" == \"--resume\" ]]; then
  shift
fi

# The framed manifest off stdin: a `TDDY-MANIFEST <json-bytes> <base64-bytes>`
# line, the base64 body, and a `TDDY-MANIFEST-END` line. A pty may rewrite
# newlines, so carriage returns are stripped before the body is decoded.
{
  IFS=' ' read -r tag json_len body_len || tag=\"\"
  json_len=${json_len%$'\\r'}
  body_len=${body_len%$'\\r'}
  manifest_body=\"\"
  manifest_ended=0
  while IFS= read -r line; do
    case \"$line\" in
      *TDDY-MANIFEST-END*) manifest_ended=1; break ;;
    esac
    manifest_body=\"$manifest_body$line\"
  done
}
[ \"$tag\" = \"TDDY-MANIFEST\" ] || { echo \"no framed manifest on stdin\" >&2; exit 1; }
[ \"$manifest_ended\" = \"1\" ] || { echo \"the framed manifest never ended\" >&2; exit 1; }
case \"$json_len\" in ''|*[!0-9]*) echo \"the framed manifest names no JSON length\" >&2; exit 1 ;; esac
case \"$body_len\" in ''|*[!0-9]*) echo \"the framed manifest names no body length\" >&2; exit 1 ;; esac
[ \"${#manifest_body}\" -eq \"$body_len\" ] || { echo \"the framed manifest's body holds ${#manifest_body} base64 bytes, not the $body_len its header names\" >&2; exit 1; }

scratch=$(mktemp -d)
trap 'rm -rf \"$scratch\"' EXIT
manifest_json=\"$scratch/manifest.json\"
manifest_env=\"$scratch/env.sh\"
printf '%s' \"$manifest_body\" | tr -d '\\r' | base64 -d > \"$manifest_json\"
json_bytes=$(wc -c < \"$manifest_json\" | tr -d ' ')
[ \"$json_bytes\" -eq \"$json_len\" ] || { echo \"the framed manifest holds $json_bytes JSON bytes, not the $json_len its header names\" >&2; exit 1; }

# The manifest's files land where they name - under the worktree, or absolute on the
# target (the session pointer and its wrapper) - honoring `executable` with 0755, and
# its worktree set lands executable
# in <worktree>/.tddy/bin, and its environment and agent argv come back as a
# sourced env file — python3 parses the JSON, bash owns the launch.
manifest_meta=$(python3 - \"$manifest_json\" \"$manifest_env\" <<'PYEOF'
import json, os, re, shlex, sys

manifest_path, env_out = sys.argv[1], sys.argv[2]
with open(manifest_path, \"rb\") as handle:
    manifest = json.loads(handle.read().decode(\"utf-8\"))

work = manifest[\"worktree_path\"]
os.makedirs(work, exist_ok=True)

for entry in manifest.get(\"files\", []):
    path = entry[\"path\"]
    target = path if os.path.isabs(path) else os.path.join(work, path)
    parent = os.path.dirname(target)
    if parent:
        os.makedirs(parent, exist_ok=True)
    with open(target, \"wb\") as handle:
        handle.write(entry[\"contents\"].encode(\"utf-8\"))
    os.chmod(target, 0o755 if entry.get(\"executable\") else 0o644)

bin_dir = os.path.join(work, \".tddy\", \"bin\")
os.makedirs(bin_dir, exist_ok=True)
for entry in manifest.get(\"worktree_scripts\", []):
    target = os.path.join(bin_dir, os.path.basename(entry[\"path\"]))
    with open(target, \"wb\") as handle:
        handle.write(entry[\"contents\"].encode(\"utf-8\"))
    os.chmod(target, 0o755)

name = re.compile(r\"[A-Za-z_][A-Za-z0-9_]*\\Z\")
with open(env_out, \"w\") as handle:
    for key, value in manifest.get(\"environment\", {}).items():
        if name.match(key):
            handle.write(\"export %s=%s\\n\" % (key, shlex.quote(value)))
        else:
            sys.stderr.write(\"ignoring an environment name the shell cannot carry: %r\\n\" % (key,))
    handle.write(\"set -- %s\\n\" % \" \".join(shlex.quote(arg) for arg in manifest.get(\"agent_argv\", [])))

sys.stdout.write(\"%s\\n%s\\n\" % (manifest[\"session_id\"], work))
PYEOF
)
session_id=$(printf '%s' \"$manifest_meta\" | sed -n '1p')
worktree=$(printf '%s' \"$manifest_meta\" | sed -n '2p')
[ -n \"$session_id\" ] || { echo \"the manifest names no session\" >&2; exit 1; }
[ -n \"$worktree\" ] || { echo \"the manifest names no worktree\" >&2; exit 1; }

# shellcheck disable=SC1090
set -a; source \"$manifest_env\"; set +a
[ \"$#\" -gt 0 ] || { echo \"the manifest names no agent to start\" >&2; exit 1; }

# The agent finds the worktree's scripts first, then the host-wide ones, then
# the inherited path — the order `target_agent_path` names on the daemon side.
case \":$PATH:\" in
  *\":$HOME/.tddy/bin:\"*) ;;
  *) PATH=\"$HOME/.tddy/bin:$PATH\" ;;
esac
case \":$PATH:\" in
  *\":$worktree/.tddy/bin:\"*) ;;
  *) PATH=\"$worktree/.tddy/bin:$PATH\" ;;
esac
export PATH

# TAILOR: the tmux session holding the agent; a tmux server shared across hosts
# wants the host in the name. Dots and colons are out: tmux reads them as
# window and pane separators.
tmux_session=\"tddy-${session_id//[.:]/-}\"
agent_pid=$(tmux new-session -d -s \"$tmux_session\" -c \"$worktree\" -P -F '#{pane_pid}' \"$@\")
case \"$agent_pid\" in ''|*[!0-9]*) agent_pid_json=\"null\" ;; *) agent_pid_json=\"$agent_pid\" ;; esac
printf '{\"tmux_session\":\"%s\",\"agent_pid\":%s}\\n' \"$tmux_session\" \"$agent_pid_json\"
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
