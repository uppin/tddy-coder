# Changeset: Permit /bin/sh under exec_roots on supervised hosts

**Date**: 2026-12-10
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 2 — one install script + templates, e2e install tests, idempotent migration

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-10-supervised-host-exec-roots-sh-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Responsibility

Render the resolved `/bin/sh` into a fresh `supervisor.yaml`'s `exec_roots` and add it, once, to an existing one on reinstall — the same live-render + migrate treatment `git`/`ssh-add`/`ssh-keygen` already get — so relayed shell commands are permitted on a supervised host.

## Boundaries

No supervisor policy semantics change; no other binary is rendered (configured harnesses stay the operator's entry — `docs/dev/todo/2026-11-08-install-renders-configured-harness-exec-roots.md` stays open); no daemon code changes.

## Placement

**Streak:** `#supervised-host` — n1 of 7
**Unit:** stack `exec-roots-sh` — position 1 of 3 (n1 · n2 · n7)
**Base:** `master`
**Why stacked:** n7's brokered probes run `/bin/sh` through the supervisor on a real host and consume this permission; n2 sits between by streak order.

## Dependencies

None — this node depends on no node of the streak.

## Draft PR contract

First push of this PR: the `__RESOLVED_SH_PATH__` template placeholder + install render/migration surface, with the failing e2e tests below. `/green` completes it in this same PR; it never merges in this state.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — its tests run `./install` into a scratch tree and load the rendered policy; no other node's behaviour is exercised
**Concurrent with:** n2, n3, n4, n5, n6
**Blocks:** n7 (on a real host its relayed `/bin/sh` needs this root; its own tests name the root in a fake policy, so the block is deployment, not compilation)

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n7      n2 ⇒ n7      (n3, n4, n5, n6: standalone)

## Affected Packages

- **install / templates** (repo root): `supervisor.yaml.production`, `install`
- **tddy-e2e**: [tests/install_supervisor.rs](../../packages/tddy-e2e/tests/install_supervisor.rs) — new acceptance tests

## Scope

- [ ] Fresh render names the resolved `/bin/sh` file under `exec_roots`
- [ ] Existing `supervisor.yaml` gains the entry once on reinstall (idempotent)
- [ ] Tests below red in pass 2, green in `/green`

## Technical Changes

### State A (Current)

`supervisor.yaml.production` renders bin dir + resolved git/ssh-add/ssh-keygen; `install` (`:1549-1584`) resolves those three and fails without them. An existing `supervisor.yaml` is kept verbatim; only `migrate_spawn_policy_keys` rewrites obsolete keys.

### State B (Target)

`install` also resolves `sh` (failing the render naming it when absent), renders `__RESOLVED_SH_PATH__`, and a migration adds the resolved file to an existing file's `exec_roots` when not already named — once, with no duplicates.

### Delta

- `supervisor.yaml.production`: one placeholder line + comment.
- `install`: resolve + render + migrate, following the existing three tools' pattern.
- `packages/tddy-e2e/tests/install_supervisor.rs`: acceptance tests.

## Acceptance Tests

### tddy-e2e (`packages/tddy-e2e/tests/install_supervisor.rs`)

- [ ] `a_fresh_install_renders_exec_roots_naming_the_resolved_sh` — fresh install's loaded policy names bin dir, git, ssh-add, ssh-keygen **and** the resolved `/bin/sh` file, never `/bin` or `/usr/bin` as a directory.
- [ ] `a_reinstall_adds_the_resolved_sh_to_an_existing_supervisor_yaml_once` — installing twice over a pre-seeded policy without the entry yields exactly one entry; a third run changes nothing.

## Decisions & Trade-offs

- **Planner's choice (operator away):** resolve `/bin/sh` on the install host like the other three tools rather than hard-coding `/bin/sh` — the file judged is the file run. Self-approved acceptance-test review recorded here, not as an operator decision.

## TODO

- [x] Record initial discovery (`2026-12-10-supervised-host-exec-roots-sh-initial-discovery.md`)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests (planner self-approved, operator away)
- [ ] TDD Green — implement with quality code
- [ ] Run the touched packages' tests (`./test -p tddy-e2e` single `--test install_supervisor`) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Linting and formatting
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
