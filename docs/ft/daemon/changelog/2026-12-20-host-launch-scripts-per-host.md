# 2026-12-20 — an installed launch script serves every session started on its host

- **A start on a tailored host takes the one call, whoever installed the script.** Launch scripts
  are cached per host in `<tddy home>/hosts/launch-scripts.yaml`. Before, a start read only its own
  session's copy, which a new session never had, so a start fell to the slow many-call path.
- **The daemon log says which path a start took**, at INFO, naming the session and host.
- **A launch scripts file that cannot be read fails the start**, naming the file, instead of
  silently starting the slow way.
- **Upgrade step:** scripts cached by an older version are not carried over. Re-run
  `PutHostLaunchScript` and `InstallHostLaunchScripts` once per host (and
  `PutHostWorktreeLaunchScript` per repository).

Feature docs: [host-service.md](../../../../packages/tddy-host-service/docs/host-service.md),
[2026-12-13-host-launch-one-call-start.md](2026-12-13-host-launch-one-call-start.md).
