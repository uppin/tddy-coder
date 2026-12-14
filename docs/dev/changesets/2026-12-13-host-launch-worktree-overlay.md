# 2026-12-13 — Install per-worktree scripts on each new target worktree

**Type:** Feature

A worktree on a Coder or SSH target carries its repository's own script set.
`RosterRecord` gains per-host per-repository sets (`WorktreeLaunchScriptSet`:
host id, repository key, `HostLaunchScript` rows), persisted inline in
`host-roster.yaml` by `HostRosterStore`. The key is `repo_key_for`: the clone
URL with scheme, user and `.git` suffix removed and the rest lower-cased, so
every spelling of one repository's URL keys the same set. `HostService` gains
`PutHostWorktreeLaunchScript` / `GetHostWorktreeLaunchScripts`, served through
`RosterPort`, and the orchestrator task tools expose the same two operations.

The one-call start manifest carries that set (`worktree_scripts`, skipped when
empty so the framed manifest is byte-identical to node 3's), and the host start
script installs it executable and byte-exact into `<worktree>/.tddy/bin` in the
same remote call, before the agent starts. The launched agent's `PATH` puts the
worktree's bin first, then the host's `~/.tddy/bin`, then the inherited path —
established by the start script on the target either way, so a hooked launch
(which already carries its concrete shim `PATH`) and a plain one agree. A
repository with no cached set starts exactly as node 3 left it, with no extra
remote call; a host set never writes into a worktree and a worktree set never
writes into `~/.tddy/bin`. The shipped Coder and SSH examples read the framed
manifest, place its files, install its worktree set and start the agent — the
reference behaviour a tailored script copies.

This closes nothing in `docs/dev/todo/` — the stack's todo delta is one
deletion (the batching entry n3 resolved) and one addition (the CI parity
entry n4 recorded; see below). It claims no `code-issues` record.

Stack: `#host-launch` 5/5 (PR #1239, branch
`feature/host-launch/worktree-overlay`, base `feature/host-launch/tools-shim`
#1238, which since the rebase carries #1238's `legacy_connect` parity fix).
Permanent state:
[host-service.md](../../../packages/tddy-host-service/docs/host-service.md)
§ Hosts roster; product note:
[2026-12-13-host-launch-worktree-overlay](../../ft/daemon/changelog/2026-12-13-host-launch-worktree-overlay.md).

## Parity verdict — `start_session_args_parity` 4/4 green

The stack's open question is closed: the suite that failed on the old n5 base
(which predated #1238's `legacy_connect` fix — ancestry proven, both PRs
cascade-rebased, this branch now contains `c4b183222`) passes on the final
tree. Observed output of exactly
`CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 ./dev cargo test -p
tddy-tool-engine --test start_session_args_parity`:

```text
running 4 tests
test the_web_fixture_lists_exactly_the_offered_and_context_filled_fields ... ok
test the_tool_offers_no_argument_the_proto_does_not_have ... ok
test every_start_session_request_field_is_offered_context_filled_or_withheld ... ok
test the_context_and_withheld_tables_name_only_real_fields_and_never_an_offered_one ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
```

`legacy_connect` resolves through all three request shapes
(`StartSessionRequest.54`, `ResumeSessionRequest.3`,
`StreamResumeSessionRequest.4` in `session.proto`).

Validation (scoped, on the final tree): `cargo fmt --check` clean; `cargo
clippy -p` with `-D warnings` clean on all seven touched packages
(tddy-agent-launch, tddy-daemon-rpc, tddy-host-roster, tddy-host-service,
tddy-service, tddy-tool-engine, tddy-tools); `./test -p` on those seven
green with `--no-fail-fast` — 2954 passed, 0 failed across all suites
(`.verify-result.txt`), incl. the five-spelling repo-key test and the
store/read acceptance tests, the shipped-example overlay test against a fake
tmux, the `PATH` order test, the one-call overlay acceptance, and the
read-only/admission list updates naming the two new tools. One stall on the
way: the disk filled mid-run (`target/debug` at 95 GiB) and four
`agent_git_ssh_acceptance` tests failed on the missing `tddy-askpass`
helper after the `./clean` recovery — both environmental, both cleared, and
the rerun suite is 5/5 green. Full-repo green is CI's job.

File-length gate (re-measured 2026-12-14 against the stack base `1ea12d57`,
production lines to the first `#[cfg(test)]`): three touched files this PR
pushed over budget stay unsplit per the operator ruling (no splits in this
streak) — `launch_manifest.rs` 531 → 583, `daemon-rpc/.../host_tools.rs`
463 → 503, `host-roster/.../roster.rs` 459 → 518 — each with a new
`oversized-file-<slug>.md` record; two already-over files grown here gain a
row (`harness_launch.rs` 638 → 653, `resume.rs` 521 → 541). Staleness left
behind on purpose (same follow-up as n3/n4 named, after the stack lands):
`packages/tddy-agent-launch/docs/module-layout.md` still claims no production
file is over 500.
