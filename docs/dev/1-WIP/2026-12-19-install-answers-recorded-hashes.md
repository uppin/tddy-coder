# Changeset: InstallHostLaunchScripts answers the installed hashes it recorded

**Date**: 2026-12-19
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 1 — one return value in one function, diagnosed; two existing test files extended
**Snapshot mode:** full — Rust change in `tddy-host-roster`

## Initial Discovery

[2026-12-19-install-answers-recorded-hashes-initial-discovery.md](./2026-12-19-install-answers-recorded-hashes-initial-discovery.md)

## Prerequisites

- ⚠ **During** — `packages/tddy-host-roster/docs/code-issues/oversized-file-roster.md` (518
  production lines, budget 500, unclaimed). The fix edits `roster.rs`; growth is kept to a line or
  two and the measurement row is updated. The split stays deferred, as the record says.

No PRD: this is a bug fix restoring the behaviour the `#host-launch` feature already documents
(`docs/ft/daemon/changelog/2026-12-13-host-launch-install-probe.md` — the install answers the
installed scripts).

## Affected packages

- [`tddy-host-roster`](../../../packages/tddy-host-roster/) — `HostRoster::install_launch_scripts`
- [`tddy-daemon-rpc`](../../../packages/tddy-daemon-rpc/) — test only; `InstallHostLaunchScripts`
  renders the roster's answer unchanged

## Summary

`InstallHostLaunchScripts` answered `installed: false` / `installed_sha256: null` for every script
after a successful install, while `host-roster.yaml` held the right hash and
`GetHostLaunchScripts` showed `installed: true` (seen 2026-12-18 on the Coder workspace
remote-big). `HostRoster::install_launch_scripts` records the hashes in the store but returns the
copies it read before recording.

## Scope

- [x] Create changeset
- [x] `HostRoster::install_launch_scripts` answers the scripts as the store holds them after
      recording (read back from the store — the single source of truth), not the pre-install copies
- [x] Update the `oversized-file-roster.md` measurement row (518 → 519)

## Technical changes

### State A

`roster.rs` `install_launch_scripts` records each `outcome.installed` script's hash, then returns
`outcome.installed` — `set.scripts.clone()` from `install.rs`, taken before recording, so each
returned `installed_sha256` is the pre-install value.

### State B

After recording, the roster reads the host's set back from the store
(`RosterStore::launch_scripts`) and returns its scripts. Every returned script `is_installed()`, with
`installed_sha256 == sha256`; the tool answer follows unchanged.

### Delta

- `tddy-host-roster/src/roster.rs`: return the re-read set's scripts instead of `outcome.installed`.
- `install::install_launch_scripts` and `LaunchInstallOutcome` are unchanged — they describe what
  was written to the host; recording is the roster's job.

## Acceptance tests

- `packages/tddy-host-roster/tests/host_launch_install_roster_acceptance.rs` —
  `a_successful_install_answers_every_script_installed_with_its_recorded_hash`: two cached scripts,
  a shell that accepts every write and the probe; the scripts `install_launch_scripts` returns are
  all `is_installed()` and each `installed_sha256 == Some(sha256)`.
- `packages/tddy-daemon-rpc/tests/host_tools_acceptance.rs` —
  `install_host_launch_scripts_answers_each_script_installed_with_its_hash`: the
  `InstallHostLaunchScripts` answer itself says `installed: true` and
  `installed_sha256 == sha256` for the script.

Both fail on master: the answer carries `installed_sha256: None` / `null`.

## Technical debt & production readiness

## Decisions & trade-offs

- **Re-read from the store** rather than stamping `installed_sha256` onto the returned copies: the
  answer then says exactly what `GetHostLaunchScripts` will say, and cannot drift from what was
  recorded. Cost: one extra store read per install (a small YAML file).
- Acceptance tests self-approved by the orchestrating agent (operator brief: small, already
  diagnosed bug fix).

## Refactoring needed

## Validation results

### /validate-changes (2026-12-19)

**Risk summary:** Critical 0 · Warning 0 · Info 2. Ordinary branch (base `master`), no stack gate.
Snapshot mode: full (off).

| File | Result |
|---|---|
| `packages/tddy-host-roster/src/roster.rs` | ✅ answers `store.launch_scripts(..)?.scripts` after recording; error propagates with `?`, no unwrap, no fallback |
| `packages/tddy-host-roster/tests/host_launch_install_roster_acceptance.rs` | ✅ new test asserts the install's own answer; Given/When/Then |
| `packages/tddy-daemon-rpc/tests/host_tools_acceptance.rs` | ✅ new test asserts the `InstallHostLaunchScripts` answer itself |
| `packages/tddy-host-roster/docs/code-issues/oversized-file-roster.md` | ✅ measurement row 518 → 519 |

**Changeset sync:** every Scope item ✅ Complete; nothing added beyond the plan.

**Build / tests (scoped, local):** `./test -p tddy-host-roster -p tddy-daemon-rpc` — 991 passed,
9 failed. All 9 (`sandboxed_codebase_{lifecycle,placement,seatbelt}_*` ×7,
`worktree_tools_acceptance::delete_worktree_refuses_*` ×2; jail startup fails with
`/bin/cat: illegal option -- -`) fail identically with `master`'s `roster.rs` — pre-existing on this
macOS host, not this change. Both new acceptance tests pass.

**Clippy:** blocked locally for both packages by the known pre-existing
`tddy-session-activity/src/session_deletion.rs:10` unused import on this host's toolchain; CI's
clippy is the gate.

- ℹ The answer now reflects the store at read time: a concurrent `put_launch_script` landing between
  the record and the re-read shows the new body as not installed — which is the truth, and what
  `GetHostLaunchScripts` would say.
- ℹ One extra store read per install (a small YAML file).
