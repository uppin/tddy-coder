# Changeset: Find openssh and gcr ssh-agent sockets for an OS user

**Date**: 2026-12-10
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 1 — one function, unit tests through the existing fs port

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-10-supervised-host-agent-sockets-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Responsibility

Add `$XDG_RUNTIME_DIR/openssh_agent` and `$XDG_RUNTIME_DIR/gcr/ssh` to `runtime_dir_agent_socket_on`'s candidates in `tddy-host-service/src/ssh_agent.rs`, matching the target probe (`tddy-ssh-key/src/target_git_key.rs:200-201`).

## Boundaries

No change to lookup order among existing candidates beyond inserting the two names as the target probe orders them; no new socket hunting (random `/tmp/ssh-*` dirs stay deliberately unhunted); the file is 803 lines — no split, minimal edit.

## Placement

**Streak:** `#supervised-host` — n3 of 7
**Unit:** standalone
**Base:** `master`
**Why standalone:** depends on no node of the streak, and no node depends on it

## Dependencies

None — standalone.

## Draft PR contract

First push of this PR: the two candidates plus the failing unit tests below. `/green` completes it in this same PR; it never merges in this state.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — unit tests over the in-memory fs port
**Concurrent with:** n1, n2, n4, n5, n6
**Blocks:** nothing

## Affected Packages

- **tddy-host-service**: [src/ssh_agent.rs](../../packages/tddy-host-service/src/ssh_agent.rs)

## Scope

- [ ] Both candidate names resolve when present as sockets
- [ ] Tests below red in pass 2, green in `/green`

## Technical Changes

### State A (Current)

Candidates: `ssh-agent.socket`, `gnupg/S.gpg-agent.ssh`, `keyring/ssh` (`ssh_agent.rs:480-487`). The ft doc `docs/ft/daemon/clone-ssh-passphrase.md` § Host requirements lists the same three plus the daemon's own `SSH_AUTH_SOCK`.

### State B (Target)

Candidates gain `gcr/ssh` and `openssh_agent`; the ft doc's host-requirements list is updated at wrap.

## Acceptance Tests

### tddy-host-service (`packages/tddy-host-service/src/ssh_agent.rs` tests)

- [ ] `finds_the_openssh_agent_socket_in_the_runtime_dir` — an `openssh_agent` socket is returned when it is the only candidate present.
- [ ] `finds_the_gcr_ssh_socket_in_the_runtime_dir` — same for `gcr/ssh`, and an earlier candidate still wins when both exist.

## Decisions & Trade-offs

- **Planner's choice (operator away):** mirror the target probe's candidate set exactly rather than inventing a daemon-host order. Self-approved acceptance-test review recorded here.

## TODO

- [x] Record initial discovery (`2026-12-10-supervised-host-agent-sockets-initial-discovery.md`)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (planner self-approved, operator away)
- [ ] TDD Green — implement with quality code
- [ ] Run the touched packages' tests (`./test -p tddy-host-service`) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p tddy-host-service -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
