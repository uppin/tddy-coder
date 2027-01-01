# tddy-host-roster-scripts

A library part of `tddy-host-roster`: what the writer of a launch script and its reader both compute
from text.

- where the scripts live on a target (`LAUNCH_BIN_DIR`, `START_SCRIPT_NAME`);
- the hash of a script and the key of a repository (`launch_script_sha256`, `repo_key_for`);
- the `tddy-tools` shim installed on a target (`tddy_tools_shim`, `src/shim_script.sh`);
- the example scripts tddy ships (`CODER_EXAMPLE`, `SSH_EXAMPLE`).
