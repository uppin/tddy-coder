# 2026-12-19 — `InstallHostLaunchScripts` answers the installed hashes it recorded

**Type:** Bug Fix

[#1256](https://github.com/uppin/tddy-coder/pull/1256). Found 2026-12-18 on the Coder workspace remote-big.

- `src/roster.rs` `HostRoster::install_launch_scripts`: recorded each script's hash in the store but
  answered the copies read **before** recording (`LaunchInstallOutcome::installed`, a clone of the
  pre-install set), so the tool answered `installed: false` / `installed_sha256: null` while
  `host-roster.yaml` held the right hash and `GetHostLaunchScripts` answered `installed: true`. It
  now reads the host's set back from the store after recording and answers that — the store stays
  the single source of truth for the installed hash. `install::install_launch_scripts` is unchanged:
  it describes what was written to the host; recording is the roster's job.
- Tests: `tests/host_launch_install_roster_acceptance.rs`
  `a_successful_install_answers_every_script_installed_with_its_recorded_hash`;
  `tddy-daemon-rpc` `tests/host_tools_acceptance.rs`
  `install_host_launch_scripts_answers_each_script_installed_with_its_hash`.
- `roster.rs` measured 518 → 519 production lines (budget 500); the split stays deferred —
  `docs/code-issues/oversized-file-roster.md`,
  [2026-12-19-split-host-roster-roster-rs.md](../../../../docs/dev/todo/2026-12-19-split-host-roster-roster-rs.md).
