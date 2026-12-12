# Changeset: Target sessions run in tmux by default (daemon)

**Date**: 2026-12-12
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — proto contract change, more than one crate (`tddy-service`, `tddy-agent-launch`, `tddy-tool-engine`), generated-code regeneration

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-12-target-tmux-default-daemon-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Affected Packages

- **tddy-service**: [README.md](../../packages/tddy-service/README.md) — `session.proto` field 47 changes type
- **tddy-agent-launch**: [README.md](../../packages/tddy-agent-launch/README.md) — effective-tmux resolution, preflight, conflict checks
- **tddy-tool-engine**: [README.md](../../packages/tddy-tool-engine/README.md) — `StartSession` tool tri-state argument

## Related Feature Documentation

- [terminal-sessions.md](../ft/daemon/terminal-sessions.md) — the target tmux contract this default extends
- [2026-12-12-target-tmux-default-daemon-prd.md](./2026-12-12-target-tmux-default-daemon-prd.md)

## Summary

`run_in_tmux` becomes a tri-state (`google.protobuf.BoolValue`), and the daemon resolves it at start: an unset choice on a start naming a Coder/SSH target means run in tmux. The existing probe and refusal then apply to every such start, and the agent tool inherits the same default.

## Background

`#target-tmux` made a target agent survive its connection, but only for a caller that sets `run_in_tmux` — and no caller defaults it on, so the protection is rarely in effect. The operator directed (2026-12-12): target sessions only, a `BoolValue` tri-state rather than a second flag, and a breaking proto change is acceptable.

## Prerequisites

### ⚠ DURING — remote_agent_launch.rs is over its file budget — `packages/tddy-agent-launch/docs/code-issues/oversized-file-remote-agent-launch.md`

This change edits the tmux-on-target command path in that file. Recorded, not fixed here: the record's own plan defers the split, and absorbing it would bury this change under a mechanical one. Keep additions to that file minimal; put new resolution logic beside the start checks instead.

### ⚠ DURING — 8 tmux tests red on macOS pre-existing — [2026-11-28-agent-launch-tmux-tests-red-on-macos.md](../todo/2026-11-28-agent-launch-tmux-tests-red-on-macos.md)

Local macOS runs of `tddy-agent-launch` tmux tests fail before this change. This node's new tests must be distinguishable from that set; CI (Linux) is the authority for the whole package.

## Responsibility

What this PR owns:

- `session.proto`: `run_in_tmux` as `google.protobuf.BoolValue` (field 47, type change), with regenerated Rust and TypeScript bindings checked in by the repo's codegen.
- The daemon's effective-tmux resolution for a start: `effective_run_in_tmux(req) -> bool` — target + unset ⇒ true; `true` ⇒ true; `false` ⇒ false; no target + unset ⇒ false — owned in `tddy-agent-launch` beside the existing start checks, and used by the target preflight (`agent_to_launch`), the host tmux launch (`CliSessionStart.run_in_tmux`), and the conflict refusal.
- The conflict refusal evaluated on the effective choice: an effectively-tmux start with `sandbox`, `sandboxed_codebase` or a split codebase host refuses as today; an explicit `false` admits those placements.
- The missing-tmux refusal's wording: `FAILED_PRECONDITION` naming tmux on the target and the explicit opt-out (`run_in_tmux = false`), returned unchanged to an agent-tool caller; unreachable remains `UNAVAILABLE`.
- The `StartSession` exec-tool argument: `run_in_tmux` as an optional boolean (absent = unset), its schema text stating the target default and the opt-out.
- The failing-then-green tests listed under Testing Plan, and the `terminal-sessions.md` State B wording at wrap.

## Boundaries

What this PR explicitly does not do:

- No web surface: the form's toggle, its default, and the missing-tmux prompt are the successor node's (`feature/target-tmux-default/web-prompt`, n2).
- No change to resume, re-attach, detach watching, or Delete semantics — resume already follows the recorded `tmux_session`.
- No host (non-target) default change: an unset choice with no target never runs in tmux.
- No fallback inside the daemon: a tmux-less target never silently runs without tmux. The fallback is a caller's explicit `false` after the refusal.
- No split of `remote_agent_launch.rs` and no parameter bundling of `launch_on_target` (see Prerequisites).

## Placement

**Streak:** `#target-tmux-default` — n1 of 2
**Unit:** stack `daemon-default` — position 1 of 2 (**n1** · n2)
**Base:** `master`
**Why stacked:** n2's request builder compiles against this node's regenerated `BoolValue` bindings and answers this node's refusal wording.

## Dependencies

None — this is the stack root. Its `## Draft PR contract` publishes the bindings and the refusal its successor compiles and prompts against.

## Draft PR contract

What lands first (API + failing tests) to unblock dependents:

- `session.proto` field 47 as `google.protobuf.BoolValue` plus regenerated bindings, compiling workspace-wide for the touched packages.
- `effective_run_in_tmux` and the tri-state `CliSessionStart`/tool-argument surface with `// TODO(n1): implement` bodies where behaviour is not yet written.
- The failing tests under Testing Plan, each failing for this node's missing behaviour.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — every test drives this node's own resolution, preflight (through a fake `RemoteShell`), or tool-argument mapping; no successor behaviour is exercised.
**Concurrent with:** n2 (its component tests inject an in-memory backend; it needs only this node's published bindings, which the contract commit provides)
**Blocks:** nothing by behaviour; n2 is stacked on this branch for its bindings.

Real dependency edges, as opposed to the branch line:

    n1 → n2 (surface: BoolValue bindings + refusal wording)

## Scope

- [ ] `run_in_tmux` is a tri-state on the wire; regenerated bindings committed
- [ ] Effective-tmux resolution for start, with the target default
- [ ] Preflight, conflict refusal and tool argument follow the effective choice
- [ ] Missing-tmux refusal names tmux and the opt-out; agent callers receive it verbatim
- [ ] Tests under Testing Plan green; touched packages verified scoped

## State A

Opt-in at every layer, as recorded in the discovery companion: proto `bool` default false, daemon probes a target only when asked, tool and web default off. Missing tmux already refuses `FAILED_PRECONDITION`; resume already follows the recorded `tmux_session`.

## State B

Target starts run in tmux unless the caller explicitly opted out; the refusal a tmux-less target produces names the opt-out, so a human caller can be prompted (n2) and an agent caller can retry deliberately.

## Testing Plan

Acceptance and unit tests, fluent style (Given/When/Then, one behaviour per test). Existing fakes: the recording `RemoteShell` stand-ins of `remote_agent_launch_acceptance.rs` and `target_start_agent/tests.rs`.

| Test | File | Validates |
|---|---|---|
| `an_unset_tmux_choice_on_a_target_start_runs_in_tmux` | `packages/tddy-agent-launch/src/start_request_checks_unit_tests.rs` | unset + SSH target ⇒ effective tmux (red until Green step 2) |
| `an_unset_tmux_choice_on_a_host_start_does_not_run_in_tmux` | same | unset + no target ⇒ no tmux (guard) |
| `an_explicit_tmux_choice_is_honoured_on_target_and_host` | same | `false` on target ⇒ off; `true` on host ⇒ on (guard) |
| `an_unset_target_start_with_a_sandbox_is_refused_as_a_tmux_run` | same | effective choice drives the conflict refusal (red until Green step 2) |
| `an_explicitly_off_target_start_with_a_sandbox_is_admitted` | same | explicit off asks for no tmux (guard) |
| `a_start_without_a_tmux_choice_leaves_it_unset_for_the_daemon_default` | `packages/tddy-tool-engine/tests/start_session_schema.rs` | tool mapping: absent ⇒ unset |
| `an_explicit_tmux_opt_out_reaches_the_request_as_false` | same | tool mapping: `false` ⇒ `false` |
| `a_target_start_with_no_tmux_choice_runs_its_agent_in_tmux` (Green) | `packages/tddy-session-lifecycle/tests/remote_target_session_acceptance.rs` | end-to-end: unset target start ⇒ tmux session `tddy-<id>` on the target; a tmux-less target refuses naming the opt-out, an unreachable one is `UNAVAILABLE` |

## TODO

- [x] Record initial discovery (`2026-12-12-target-tmux-default-daemon-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-service`, `./test -p tddy-agent-launch`, `./test -p tddy-tool-engine`) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p <pkg> -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## Green steps (for the implementer)

1. Change `session.proto` field 47 to `google.protobuf.BoolValue`; regenerate bindings (`packages/tddy-service` codegen, TS gen for `tddy-client-web`); fix compile errors at every `run_in_tmux` reader by introducing `req.run_in_tmux` as `Option<bool>` access — no behaviour change yet. Verify: `cargo build -p tddy-service -p tddy-agent-launch -p tddy-tool-engine`.
2. Add `effective_run_in_tmux(req)` beside the start checks with its unit table; wire it into `refuse_a_conflicting_tmux_run_start` (effective choice) — explicit `false` admits sandbox/split placements. Verify the unit tests.
3. Pass the effective choice to `agent_to_launch` and `CliSessionStart.run_in_tmux`; the probe, tmux command and `tmux_session` recording already key off that bool. Verify the acceptance tests for unset/true/false target starts.
4. Extend the missing-tmux refusal wording to name the opt-out, keeping `TmuxNotOnTarget` → `FAILED_PRECONDITION` and transport failure → `UNAVAILABLE` distinct. Verify the refusal tests.
5. Make the tool argument optional (`run_in_tmux` absent = unset) and update its schema text. Verify `start_session_schema` tests.
6. Scoped gates: `./test -p tddy-service -p tddy-agent-launch -p tddy-tool-engine`, `./dev cargo clippy -p tddy-agent-launch -p tddy-tool-engine -- -D warnings`, `cargo fmt`. Note the pre-existing macOS tmux failures (Prerequisites) rather than chasing them.
