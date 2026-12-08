# Changeset: `#bounds` sweep (3 of 3): fix the engine's `#[path]` refusal, then split the daemon-host files and shorten `DaemonSessionHost::new`

**Date**: 2026-12-06
**Status**: 🚧 In Progress (plan approved by the operator 2026-12-06; execution started 2026-12-08)
**Type**: Refactor, with one engine fix that carries its own failing test
**Complexity**: 4/5. An engine behaviour fix (TDD) in `tddy-code-restructuring`, two engine
splits it unblocks, one engine move, and one **operator-consented hand regrouping** of the
65-field `DaemonSessionHost`, with about 140 field-access rewrites in `tddy-session-lifecycle`.

## Initial Discovery

[initial-discovery](./2026-12-06-bounds-sweep-daemon-host-initial-discovery.md).

## The `#bounds` sweep: three PRs by area (operator 2026-12-06)

| PR | Branch | Items | Changeset |
|---|---|---|---|
| #1172 | `feature/bounds/sweep` | 5 metrics, 6 coder, 7 log_follower, 8 tmux_reattach, 10 mount, 12 desktop lib | `2026-12-06-bounds-sweep-small-crates.md` |
| #1173 | `feature/bounds/sweep-livekit` | 1 session_room, 2 peer discovery, 3 supervisor, 4 participant `run` | `2026-12-06-bounds-sweep-livekit.md` |
| **#1174 (this)** | `feature/bounds/sweep-daemon-host` | engine `#[path]` fix, 9 project_home, 11 agent_tool_sockets, 13 connection_service, 14 `DaemonSessionHost::new` | this file |

Each PR is standalone off `master`, and they run serially through the one build slot. This PR runs
third.

## Placement

`#bounds` sweep node n15. Standalone off `master`, since stack #1147 has fully merged. Every
`#bounds` node is an inherited dependency, all merged. #1168 (n17) edits
`tddy-session-lifecycle/src/terminal_session_adapter.rs`, which **this PR does not touch**. Re-check the
overlap at rebase time.

## Affected Packages

- `tddy-code-restructuring` (engine fix). The README section on module resolution, if it names the
  rule.
- `tddy-daemon-kernel`, `tddy-daemon-rpc`, `tddy-session-lifecycle`. No dev doc changes: public paths
  stay reachable, and `DaemonSessionHost`'s fields are private.

## Related Feature Documentation

None. This is a behaviour-preserving restructure. The engine fix is pinned by its own failing test,
not by a PRD.

## Backlog

| # | Record | Master | Deferred by |
|---|---|---|---|
| — | `docs/dev/todo/2026-12-05-restructure-move-item-ignores-path-attr.md` (engine TODO) | blocks 9 and 11 | #1138 (`#bounds` 6/13) |
| 9 | `tddy-daemon-rpc/docs/code-issues/oversized-file-project-home.md` | 518 | #1144 (`#bounds` 12/13) |
| 11 | `tddy-daemon-kernel/docs/code-issues/oversized-file-agent-tool-sockets.md` | 512 | #1145 (`#bounds` 13/13) |
| 13 | `tddy-session-lifecycle/docs/code-issues/oversized-file-connection-service.md` | ~437 by `restructure lines` (2026-11-20); 600 whole file; 15 by the gate counter | #533 first; #1144 |
| 14 | `tddy-session-lifecycle/docs/code-issues/complexity-svc-host-builders-new.md` | `new` 108 lines (L37–144), 10 params | #876 first; `#bounds` |

## Technical Changes

### Step 1: engine fix (TDD, its own commits, first)

- **Red.** Add an acceptance test in `tddy-code-restructuring`. Its fixture crate declares
  `#[cfg(test)] #[path = "x_tests.rs"] mod tests;` beside `x.rs`, and a `move_item` elsewhere in that
  crate must pass `check --deep` and apply. Today it is refused with
  `` `mod tests;` leads to neither `tests.rs` nor `tests/mod.rs` ``.
- **Green.** The module-file resolution honours a `#[path = "…"]` attribute on the `mod` declaration,
  resolved relative to the declaring file's directory, as rustc does. The same message comes from two
  sites, `crate_move/module_files.rs:80` and `backends/rust/module_reparent/survey.rs:215`, so the
  fix goes into the resolver they share, or into both if they share none.
- The TODO is **deleted by the fixing commit**.

#### Execution notes (2026-12-08)

- **The defect was *not* already fixed on master** — the earlier report was wrong. All three
  acceptance tests of `tests/move_item_path_attribute_acceptance.rs` were run against `master`-equivalent
  code and failed with the refusal the TODO records. The fix therefore lands here, per the plan.
- **The fix**: the scanner (`crate_move/source_scan`) now reads a `#[path = "…"]` attribute attached
  to a `mod` declaration into `ChildModule.path` (walked from the masked tokens, so comments and
  literals are invisible; the value is read from the raw text between the `=` token's end and the
  `]` token's start), and `crate_move/module_files.rs` resolves such a child against the **declaring
  file's own directory**, not the module's children directory — for an inline module, against the
  directory the inline module would be a `mod.rs` of, which is rustc's rule. The resolution lives in
  the shared `declared_file`, used by the crate-wide file walk every `move_item` survey and
  `reparent_module`/cross-crate move runs.
- **The second message site** (`backends/rust/module_reparent/survey.rs:215`) needed **no fix**: it
  fires for a `reparent_module` whose *moved* module is itself `#[path]`-placed, and that refusal is
  by design (`reparent_module` cannot follow the attribute) — the survey's `cannot_be_followed`
  reports it before the file lookup runs.
- **The static-check acceptance test's expectation was corrected, not weakened**: a plain `check`
  of an item-anchored plan reports, by design, exactly one finding — the deep-check note
  (`static_check_item_anchors.rs` pins that shape) — so `findings.is_empty()` could never hold on
  any engine. The test now asserts the finding set is exactly that note, which pins what it meant
  to pin: the `#[path]` module no longer refuses the static check.
- **Scope of the fix**: only *finding* files honours `#[path]`. Every relocation path
  (`move_module_to_crate`'s carried set, `reparent_module`) keeps its own deliberate `#[path]`
  refusals, so no move can silently misplace an attribute-placed file.
- The two acceptance **apply** tests and the focused unit tests
  (`finds_a_child_placed_with_a_path_attribute_beside_its_declaring_file`,
  `refuses_a_child_whose_path_attribute_leads_to_no_file`) went green with the fix.

### Step 2: item 11, `agent_tool_sockets.rs` (512 → ~367)

`move_item` with `name` → `agent_tool_sockets/bind.rs`. It moves `user_socket_fds`,
`InheritedAgentToolSocket`, `adopt_user_sockets_from_environment`, `adopt_user_descriptors`,
`adopt_user_descriptors_on`, `acquire_agent_tool_socket_on` and `bind_embedded_socket_on` (~145),
the record's own seam. (`adopt_user_descriptors`, the `DiskFs` wrapper the original list left out,
joins its `_on` sibling: the seam must be contiguous and the pair is one unit.) Re-export
is `outside`. The file's own `#[path = "agent_tool_sockets_tests.rs"]` test module (L514) is the
exact shape Step 1 fixes, so this item is that fix's live proof.

Executed 2026-12-08 as two engine plans (`bind-1` creates `bind` and moves `user_socket_fds`;
`bind-2` moves the rest into it): `check --deep` clean, apply clean, `verify --against HEAD` clean.
The engine left the `outside` facades (`pub use …::bind::user_socket_fds;` and the grouped one),
re-pointed the placed test module's reference with an explicit import, and widened
`acquire_agent_tool_socket_on` to `pub(super)` for its one caller in the origin. Result:
`agent_tool_sockets.rs` 515 → 387 whole lines (~384 production), `bind.rs` 145.

### Step 3: item 9, `exec_tool/project_home.rs` (518 → ~355)

`move_item` with `name` → `project_home/daemon_home.rs`. It moves `DaemonProjectHome` + impl and
`registered_project` (~163). Re-export is none (`pub(super)`). `project_home/` already has 10 children.
The crate's `#[path]` module is `work_queue/project_stacks.rs:309`, which is unblocked by Step 1.

Executed 2026-12-08 as two engine plans (`daemon_home-1` creates `daemon_home` and moves
`DaemonProjectHome` with its impl; `daemon_home-2` moves `registered_project` into it):
`check --deep` clean, apply clean, `verify --against HEAD` clean. The engine widened the moved
private members to `pub(super)` for the sibling-module callers and re-pointed the callers in the
`project_home` children and `work_item_git_tools`. Result: `project_home.rs` 534 → 327 whole lines
(~325 production), `daemon_home.rs` 217. Scoped gates: `cargo check -p tddy-daemon-rpc --tests`,
`clippy -p tddy-daemon-rpc --all-targets -- -D warnings`, `cargo fmt` — clean. The package's test
run is CI's: the local baseline build exceeded this host's disk (recorded in the PR body); master
is green on `tddy-daemon-rpc`, so the post-move failing set must be empty on CI.

### Step 4: item 13, `connection_service.rs`

`move_item` of `DaemonRpcHandler` (struct + doc + impl, L425–476, ~52) into the existing
`connection_service/daemon_rpc_handler.rs`. **Closure counter: `tddy-tools restructure lines`**
(operator 2026-12-06: *"Close on restructure lines"*). The expected count is ~385, so the record is
deleted with that measurement. The 22 `#[cfg(test)] mod *_tests;` declarations stay where they are.

Executed 2026-12-08 as one engine plan: `check --deep` clean, apply clean (the engine widened
`DaemonRpcHandler` and its two fields to `pub(super)` for the builder that constructs it, copied
the moved text's imports, and tidied the destination's now-redundant `use super::DaemonRpcHandler;`),
`verify --against HEAD` reports the re-pointed construction in `svc_host_builders.rs` as the one
delta — rustfmt collapsed the multi-line struct literal onto one line, so the accounting reads six
statements lost and one gained for what is the same rewritten statement. Result:
`connection_service.rs` 600 → 557 whole lines; `daemon_rpc_handler.rs` 300 → 347. Scoped gates:
`clippy -p tddy-session-lifecycle --all-targets -- -D warnings`, `cargo fmt` — clean; the apply's
own compile gate ran `cargo check --all-targets` over the package. The test run is CI's (disk, see
Step 3).

### Step 5: item 14, `DaemonSessionHost::new` (108 → ≤ 60)

**Operator consent, 2026-12-06:** *"Hand-group the defaults"*. This is a hand-authored regrouping,
because no engine operation shortens a struct literal. Three private sub-structs, each with a
`Default` (or a named constructor where `Default` would mislead):

| Group | Fields (constant at construction) | ~Literal lines removed |
|---|---|---|
| `HostPorts` (`::unwired()`) | `room_directory`, `room_tokens`, `room_connector`, `session_delta_stores`, `room_broadcast`, `session_rooms`, `session_admissions`, `session_reach`, `terminal_exposure`, `split_rooms`, `coder_credentials` | 11 |
| `HostInstalls` (`Default`, every slot `None` until a `with_*` installs it) | `credential_vaults`, `session_tokens`, `coding_agent_launcher`, `approval_routes`, `model_registry`, `session_notification_bus`, `project_notification_log`, `session_watches`, `automations`, `metrics_store`, `trunk_watching`, `codebase_watching`, `metrics`, `rpc_families`, `askpass`, `tab_jail_spawn`, `tab_target_shell` | 22 (with comments) |
| `HostRegistries` (`Default`, fresh in-memory stores) | `tab_jails`, `jail_relaunch`, `rpc_activity`, `agent_activity_hub`, `agent_conversation_frames`, `pending_answers`, `path_access_requests`, `session_agent_inference`, `remote_hook_followers`, `hosted_agent_clones`, `agent_conversations`, `notification_relay`, `sandbox_rpc_bridge`, `session_closes`, `session_list_feeds` | 22 |

- The literal shrinks by ~55 lines and gains 3. `new` lands near 56.
- The fields keep their names and doc comments, and move into the group structs.
- There are about **139 access sites** in `tddy-session-lifecycle` (`self.metrics` → `self.installs.metrics`).
  These are rewritten by hand, compile-guided. The fields are private, so nothing outside the crate
  changes.
- The group structs live in `connection_service/svc_host_groups.rs`. That keeps
  `connection_service.rs` shrinking, because the struct declaration loses ~43 field blocks.
- The 10 parameters are unchanged. The record breaches length only.

Executed 2026-12-08 as the consented hand regrouping. `connection_service/svc_host_groups.rs` now
holds the three group structs with the fields' own doc comments (the sixteen `[`Self::with_*`]`
intra-doc links are respelled `[`DaemonSessionHost::with_*`]` so they keep resolving from the group
file); `HostPorts::unwired()` carries the no-op constructors, `HostInstalls` derives `Default`
(clippy's `derivable_impls`), `HostRegistries::default()` builds the fresh stores. The host keeps
three fields: private `ports` and `registries`, and `pub(crate) installs` — the one group a
crate-root module (`rpc_families.rs`) reads, matching the field's old `pub(crate)` reach exactly.
The 122 access sites were rewritten mechanically (`self.<field>` → `self.<group>.<field>`, method
calls excluded) and the compile gate named the stragglers: five chain-wrapped sites, one
`snapshot.rpc_families`, and **seven false positives reverted** — `LocalExecTools`,
`CliManagerTerminalRoster` and `TurnLoopsThisDaemonCanOpen` carry same-named fields of their own.
The comment multiset is preserved: 43 field doc comments moved verbatim, the literal's four
field-specific comments carried across, nothing deleted.

Result: `new` 108 → **57** lines (≤ 60); `connection_service.rs` 557 → **413** whole lines, **288**
by `tddy-tools restructure lines`; `svc_host_groups.rs` 238. Scoped gates: `cargo check
-p tddy-session-lifecycle --tests`, `clippy -p tddy-session-lifecycle --all-targets -- -D warnings`,
`cargo fmt` — clean. The test run is CI's (disk).

## Callers

- Steps 2–4: child modules in the same crate, with `outside` re-exports. Expected rewrites outside
  the targets: none.
- Step 5: ~139 in-crate field accesses, listed per file in the PR. None outside `tddy-session-lifecycle`.

## Baseline (at execution, once the build slot is granted)

Before Step 1, run once
`./test -p tddy-code-restructuring -p tddy-daemon-kernel -p tddy-daemon-rpc -p tddy-session-lifecycle`,
and record the counts and the failing test names. Note `sandbox_behavior_acceptance`'s known macOS
failures (memory `daemon-sandbox-behavior-acceptance-preexisting-failures`). Step 1's new test must be
red, then green. After Step 5:

1. `./dev cargo fmt --check`
2. clippy on the four packages
3. the same `./test` run, with the failing set equal by name, plus Step 1's test now green
4. the comment-line multiset (Step 5 moves doc comments, so count them per group)
5. `restructure verify --against <pre-step-2 ref>` for Steps 2–4
6. the file-length gate
7. `new` ≤ 60 lines
8. `/analyze-code-issues`, which must add no record

## Decisions & Trade-offs (operator, 2026-12-06)

- **PR shape**: three PRs by area.
- **`#[path]` defect**: *"Fix the engine first"*. Step 1 is in this PR, ahead of the moves it unblocks.
- **`connection_service.rs`**: *"Close on restructure lines"*.
- **`DaemonSessionHost::new`**: *"Hand-group the defaults"*. This is the one place in the sweep where
  code is moved by hand, with consent.
- Behavioural tests: Step 1's engine acceptance test only; none for the moves or the regroup (operator 2026-12-06: "No extra tests").

## Scope

- [ ] Baseline recorded (needs the build slot)
- [ ] Step 1: red test, then the engine fix; TODO deleted
- [ ] Steps 2–4: plan, check --deep, apply, verify, commit each
- [ ] Step 5: hand regrouping, compile-guided, one commit
- [ ] Gate passes; records 9, 11, 13 and 14 deleted, with final measurements in the changelog entry

## Final Checklist

- [ ] 4 records and 1 engine TODO closed
- [ ] No new code-issue record
- [ ] Every other engine defect hit at execution has a `docs/dev/todo/` entry
- [ ] `docs/dev/changesets/2026-12-06-bounds-sweep-daemon-host.md` at wrap
