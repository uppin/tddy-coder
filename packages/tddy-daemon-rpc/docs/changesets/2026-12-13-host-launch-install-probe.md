# 2026-12-13 — Install and probe tools over the roster

**Type:** Feature

`DaemonHostTools` implements the install and probe tools: each verifies the
host is on the project-home session's roster, then installs (scripts plus
probe output) or probes (output alone) through `HostRoster`. Answers carry
`host_id`; the install answers `installed` rows (`name`, `body`, `sha256`,
`updated_unix_ms`, `installed_sha256`, `installed`) with `probe_output`, the
probe answers `probe_output`. Covered by `tests/host_tools_acceptance.rs`
(install answers the outcome and marks the scripts installed, probe answers
the installed start script's probe, off-roster install refused); the fixture
shells gained a scripted per-host `ShellForHost`.

Cross-package record:
[`2026-12-13-host-launch-install-probe`](../../../../docs/dev/changesets/2026-12-13-host-launch-install-probe.md).
