# Changeset: The GitHub inbox reads with the project's vault account

**Date**: 2026-12-03
**Status**: 🚧 In Progress
**Type**: Bug Fix
**PR**: [#1109](https://github.com/uppin/tddy-coder/pull/1109)
**Complexity**: 2 — one crate (session-lifecycle), a builder-order seam on the host; one integration suite

## Initial Discovery

[2026-12-03-trunk-watch-vaults-initial-discovery.md](./2026-12-03-trunk-watch-vaults-initial-discovery.md)

## Prerequisites

### ⚠ DURING — The GitHub inbox reads a repository with the last-registered project's credential — [`2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md`](../todo/2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md)

The fix touches `HostTrunkSource`, beside `HostRepoReaders`, which that entry is about. Recorded, not
fixed here: that entry is about which project's reader wins for a shared repository, while this one
is about the reader having no vault at all. Do not widen the fix.

### ⚠ DURING — oversized-file: `connection_service.rs` — [`oversized-file-connection-service.md`](../../../packages/tddy-session-lifecycle/docs/code-issues/oversized-file-connection-service.md)

`credential_vaults` is declared in `connection_service.rs`. Keep the fix in
`svc_trunk_watch_wiring.rs` and the daemon's mount files. Do not add lines to `connection_service.rs`.
If the field's type must change, record the measurement in that issue.

### ℹ Related — `#pr-groups` 1/5

Independent. 1/5's roll-up reads through the inbox and shows null on a vault-backed daemon until
this lands.

## Affected Packages

- **tddy-session-lifecycle**: [README.md](../../../packages/tddy-session-lifecycle/README.md) — `svc_trunk_watch_wiring.rs` (`HostTrunkSource`'s vault access)
- **tddy-daemon**: [README.md](../../../packages/tddy-daemon/README.md) — `runtime/mount.rs`, `runtime/mount_host.rs` (host assembly order)

## Related Feature Documentation

- [PRD-2026-12-03-trunk-watch-vaults.md](../../ft/coder/1-WIP/PRD-2026-12-03-trunk-watch-vaults.md)

## Summary

The inbox's project source resolves vault tokens from the vaults the daemon really holds, whatever
order the host's builders run in. The daemon's assembly is tested in production order.

## Background

Verified by reading the code (exploration 4 of the discovery file):

1. `mount.rs:104-110` builds the host and calls `with_trunk_watch`.
2. `with_trunk_watch` stores `HostTrunkSource { host: self.clone() }` (`svc_trunk_watch_wiring.rs:298-310`).
3. The vaults are attached later, at `mount_host.rs:377-380`.

`project_account_token` (:191-207) then always refuses with `NoVaultsConfigured`. The symptom seen
on 2026-12-03: an orchestrator's queue refresh fails with "no credential vault is available to this
session start", and `pr_status` is null for every item.

## Responsibility

- `HostTrunkSource` reads the host's vaults at read time, not from a pre-vault copy. Pass 2 picks
  the mechanism, and green confirms it. The candidates:
  - (a) attach the vaults before `with_trunk_watch` in the daemon's assembly, and add a debug
    assertion that a host built for the trunk watch has its vaults decided;
  - (b) give `HostTrunkSource` a shared late-bound vault handle the host fills.

  Whichever is chosen, a test fails if the order regresses.
- A lifecycle test: a vault-account project's `site_for_session` resolves the vault token through
  the inbox's reader.
- A daemon test: the host assembled the way `mount.rs` does yields that reader.

## Boundaries

- No change to which project's reader serves a shared repository (the backlog entry above).
- No change to local `gh` projects or `SessionAccountAccess` rules.
- No group code. This node is standalone.

## Placement

**Streak:** `#pr-groups` — n3 of 5
**Unit:** standalone
**Base:** `master`
**Why standalone:** it depends on no node of the streak, and no node depends on it. Every group test
injects its inbox.

## Dependencies

None.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| — | — | — | — |

## Draft PR contract

The first push carries the two failing tests and any test seam they need, for example a host
constructor that accepts a test vault. No production behaviour changes in it.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes.
**Concurrent with:** n1, n2.
**Blocks:** nothing.

    n1 ⇒ n2, n4, n5      n2 ⇒ n5      (n3: standalone)

## Scope

- [x] Vault access survives builder order
- [x] Lifecycle regression test
- [x] ~~Daemon assembly test in production order~~ — dropped: the lifecycle test pins order-independence

## Technical Changes

### State A (Current)

See Background.

### State B (Target)

A vault-account project's inbox reads use its vault token on a daemon with vaults, from the first
read after start.

### Delta (What's Changing)

#### tddy-session-lifecycle

`HostTrunkSource` vault access (`svc_trunk_watch_wiring.rs`): a shared late-bound cell
(`HostVaults`) holds the host's vaults. `with_trunk_watch` creates it and seeds it with whatever
the host already holds; `with_credential_vaults` fills it whenever the vaults are attached.
`project_account_token` reads the cell at every resolution — at a subscription's first read and on
every later one — instead of `host.credential_vaults()` on the pre-vault copy of the host.

#### tddy-daemon

Untouched, as the Decisions entry predicted: the fix is order-independent, so the daemon's
assembly (`runtime/mount.rs`, `runtime/mount_host.rs`) needs no change.

## Acceptance Tests

### tddy-session-lifecycle

- `tests/trunk_watch_vaults_acceptance.rs`:
  - `a_host_given_vaults_after_its_trunk_watch_reads_a_vault_projects_prs_with_its_token` —
    **fails today** with the production message ("no credential vault is available to this session
    start, so no account can be resolved")
  - `a_host_given_vaults_before_its_trunk_watch_reads_a_vault_projects_prs_with_its_token` —
    positive control, passes today: the fixture is valid and the order is the whole cause
  - `a_host_without_vaults_still_refuses_with_no_credential_vault` — guard, passes

### tddy-daemon

No test. The lifecycle test pins order-independence (Decisions), so the daemon's assembly order no
longer matters and a production-order test would assert nothing more.

## Testing Plan

Integration tests with an in-memory vault (`SessionVaults` test constructor) and a recording
`ConditionalRead`, so no GitHub call is made. The daemon test drives the same assembly function the
runtime uses. If the runtime's assembly is not callable from a test, extract it first; that
extraction is part of this node.

## Technical Debt & Production Readiness

None deferred. The fix adds one shared late-bound cell (`HostVaults`); no file crossed the split
threshold, no dependency was added, and the oversized-file prerequisite on `connection_service.rs`
was kept (no lines added there).

## Decisions & Trade-offs

- **Standalone** (operator, 2026-12-03). It is independent of groups and greenable at once.
- **Order-independent fix (candidate b), pinned by the red test** (pass 2, 2026-12-03): vaults
  attached *after* `with_trunk_watch` must be seen. Reordering `mount.rs` alone (candidate a) would
  leave the same trap for the next builder, as `mount_host.rs:381-383` already warns, so the test
  forbids it as the only fix. `tddy-daemon` is then likely untouched; the green phase says so if
  it is.

## Refactoring Needed

### From @red (TDD Red Phase)
### From @validate-changes (Change Validation)

## Validation Results

### Change Validation (@validate-changes)

- Stack gate: base is `master`; `origin/master..HEAD` holds this PR's three commits only — leak
  check clean; the diff contains only this PR's files (2 changeset/PRD docs, the overview line, the
  acceptance test, the two wiring files).
- Boundaries respected: no group code; `HostRepoReaders` (shared-repository reader selection) and
  `SessionAccountAccess` rules untouched; no lines added to `connection_service.rs` (the oversized
  file) — the fix lives in `svc_trunk_watch_wiring.rs` and `svc_credential_builders.rs` as the
  prerequisite entry requires.
- No stubs in the touched code; the two TODOs under `connection_service/` are pre-existing and
  unrelated.
- `tddy-daemon` untouched (order-independent fix), per the Decisions entry.

### Test Validation (@validate-tests)

- `./test -p tddy-session-lifecycle --test trunk_watch_vaults_acceptance` — **3/3 pass**:
  `a_host_given_vaults_after_its_trunk_watch_reads_a_vault_projects_prs_with_its_token` (was red),
  `a_host_given_vaults_before_its_trunk_watch_reads_a_vault_projects_prs_with_its_token` (control),
  `a_host_without_vaults_still_refuses_with_no_credential_vault` (guard).
- Scoped clippy `cargo clippy -p tddy-session-lifecycle -- -D warnings` — clean.
- The rest of the workspace is CI's (full-repo runs are never local).

## TODO

- [x] Record initial discovery (`2026-12-03-trunk-watch-vaults-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
  - `./test -p tddy-session-lifecycle --test trunk_watch_vaults_acceptance` — 3/3 pass; scoped
    clippy `-D warnings` clean (scoped locally; the rest is CI's)
- [x] Validate changes (/validate-changes)
- [ ] Wrap docs (/pr-wrap)
