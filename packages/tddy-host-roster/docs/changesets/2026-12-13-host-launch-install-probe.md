# 2026-12-13 — Install and probe host launch scripts on the target

**Type:** Feature

`install.rs` installs a host's cached launch script set onto that host through
its remote shell and probes it there, starting nothing. `install_launch_scripts`
fails for a set with no scripts and makes no call; otherwise it writes each
script body to `~/.tddy/bin/<name>` (each body on its install command's stdin,
made executable — the name quoted, the leading `~` left for tilde expansion),
then runs the start script's `--probe` and answers the installed scripts with
the probe's output. A failed write or probe fails carrying its stderr, and an
empty stderr still names the exit status. `probe_launch_scripts` runs only the
installed start script's `--probe`. `HostLaunchScript` gains
`installed_sha256` (empty when this exact body was never installed there) with
`is_installed`; `put_launch_script` keeps the record installed for a put of
the very body already installed and clears it for any other body, and
`record_installed_launch_script` stamps one name's hash — refusing a host or
name with nothing cached. `HostRoster::install_launch_scripts` and
`probe_launch_scripts` resolve the caller's roster, take the shell from the
shared `ShellForHost` port, and record installed hashes only when every write
and the probe succeeded. `NoLaunchScripts` and the install/probe port methods
map through `RosterPort`. Covered by
`tests/host_launch_install_acceptance.rs` (writes plus probe output, failed
probe names the probe's stderr, empty set writes nothing, unreachable shell
records nothing), `tests/host_launch_install_roster_acceptance.rs`
(installed-hash record, put-clears semantics, probe through the roster) and
`tests/support`.

Cross-package record:
[`2026-12-13-host-launch-install-probe`](../../../../docs/dev/changesets/2026-12-13-host-launch-install-probe.md).
