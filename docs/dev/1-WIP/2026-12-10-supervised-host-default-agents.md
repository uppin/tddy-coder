# Changeset: Serve a default agent on a fresh supervised install

**Date**: 2026-12-10
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 2 — install script + template, e2e install tests

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-10-supervised-host-default-agents-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Responsibility

Render a default `allowed_agents` in `daemon.yaml.production` and add it on reinstall to an existing `daemon.yaml` that lacks the key — following the existing obsolete-`supervisor:`-block removal precedent of editing only what install owns.

## Boundaries

No daemon config-semantics change; `codex-acp` is excluded (install makes it mandatory only when listed, and a fresh host may have no `node_modules` — listing it would fail the install); operator lists are never rewritten.

## Placement

**Streak:** `#supervised-host` — n4 of 7
**Unit:** standalone
**Base:** `master`
**Why standalone:** depends on no node of the streak, and no node depends on it

## Dependencies

None — standalone.

## Draft PR contract

First push of this PR: the template block + install addition surface, with the failing e2e tests below. `/green` completes it in this same PR; it never merges in this state.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — install e2e over a scratch tree
**Concurrent with:** n1, n2, n3, n5, n6
**Blocks:** nothing

## Affected Packages

- **install / templates** (repo root): `daemon.yaml.production`, `install`
- **tddy-e2e**: install acceptance tests

## Scope

- [ ] Fresh render lists the five default agents and the daemon config loads with them
- [ ] Existing keyless `daemon.yaml` gains the default once; an existing list is untouched
- [ ] Tests below red in pass 2, green in `/green`

## Technical Changes

### State A (Current)

`daemon.yaml.production` (185 lines) ends at `allowed_tools`; `DaemonConfig::allowed_agents` defaults empty (`config.rs:266`). `install` preserves an existing `daemon.yaml`, removing only an obsolete top-level `supervisor:` block.

### State B (Target)

Template carries the default list; install appends it when the key is absent (the `drop_top_level_yaml_block` precedent, inverted), saying so.

## Acceptance Tests

### tddy-e2e (install tests)

- [ ] `a_fresh_install_serves_the_default_agents` — fresh `daemon.yaml` loads via `DaemonConfig` with exactly the five default ids.
- [ ] `a_reinstall_adds_default_agents_only_where_none_are_configured` — keyless existing file gains them once (second run a no-op); a file with its own list is byte-identical after reinstall.

## Decisions & Trade-offs

- **Planner's choice (operator away):** default = dev's list minus `stub` (a test double) and `codex-acp` (bundle-gated). Self-approved acceptance-test review recorded here, not as an operator decision.

## TODO

- [x] Record initial discovery (`2026-12-10-supervised-host-default-agents-initial-discovery.md`)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (planner self-approved, operator away)
- [ ] TDD Green — implement with quality code
- [ ] Run the touched packages' tests (`./test -p tddy-e2e` single `--test`) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Linting and formatting
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
