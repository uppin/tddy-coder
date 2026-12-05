# 2026-12-05 — Wire the hosts roster onto the host service

**Type:** Feature

The daemon half of `#host-roster` 4/10 ([#1123](https://github.com/uppin/tddy-coder/pull/1123)).

- **Wiring** (`src/host_roster_wiring.rs`, called from `open_served` after the Coder
  wiring) — builds one `HostRoster` over this daemon's sessions and installs its
  `RosterPort` on the mounted `HostServiceImpl` with `with_host_roster`; a
  `RosterPoller` ticking every five seconds is spawned with it. Every port is filled
  from what the daemon already holds:
  - the **directory** of hosts a person can add: the known daemon hosts (the durable
    registry joined with the live roster, as `ListKnownHosts` serves) plus the derived
    hosts — this daemon's SSH-config aliases and, when vaults are wired, the subject's
    Coder workspaces. Sources registered on the service with `with_derived_host_source`
    are not visible to the roster; the two sources the service always builds are
    replicated.
  - the **lifecycle resolver**, mirroring `wire_coder`: `HostLifecycles` with the Coder
    kind over the one credential source behind `CoderAccounts`. Without vaults the
    credential source refuses as a locked vault, and that refusal is what a Coder
    host's lifecycle read reports.
  - the **remote shells** for disk probes: an SSH alias or Coder workspace parsed from
    the host id and reached as a session start reaches it; a daemon host id names no
    shell and says so.
  - **daemon disk**: this daemon's own from its data dir's filesystem; another
    daemon's through `GetHostDisk` forwarded over the common room. The forward carries
    no session token — the common room attests the caller daemon, not the person — so
    a token-requiring peer refuses, and that refusal is the roster's unreachable reason
    for that daemon's disk.

An unwired capability returns its real error everywhere; nothing answers with a
placeholder value.
