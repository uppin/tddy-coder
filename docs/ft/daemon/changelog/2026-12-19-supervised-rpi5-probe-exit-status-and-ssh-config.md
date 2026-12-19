# 2026-12-19 — Brokered probes decode exit codes and keep stderr

- Brokered host probes (`GetHostTooling`, `GithubCli`, tmux) decode plain exit
  codes as `(code & 0xff) << 8`, so exit-1 results (`git config` unset,
  logged-out `gh`, no tmux server) no longer report "killed by a signal".
- Brokered stderr is forwarded into probe output and failure messages, so `gh
  auth status` classifies correctly and a missing `~/.ssh/config` reads as
  empty rather than failed.
- `ListSshConfigHosts` tracks `Include` cycles with lexical path normalization
  instead of in-process `canonicalize()`, listing `0700 ~/.ssh` homes.
