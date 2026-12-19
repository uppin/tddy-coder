# 2026-12-19 — Local and orchestrated sessions settle SSH keys through `tddy-tools git-ssh`

**Type:** Bug Fix

`#orch-git-ssh` 1/2 ([#1243](https://github.com/uppin/tddy-coder/pull/1243)).

- `src/shim_script.sh`: the target `tddy-tools` shim delegates `git-ssh` to the next executable `tddy-tools` on `PATH` (skipping its own directory) and fails readably when there is none.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-19-orch-git-ssh-wrapper.md).
