# The daemon's agent roster reads the coding agents the daemon loaded

**Type**: Bug fix
**Complexity**: 1/5
**Snapshot mode:** full

## Responsibility

- In a running daemon, a coding agent's roster entry (`ListSessionAgents`, `StreamSessionAgents`) carries the `transport` and
  `permission_policy` of its spec. Today both are empty.
- No code moves, no new dependency, no proto change.

## The bug

`DaemonSessionHost::new` is given the daemon's coding agents, keeps them in its `coding_agents` field, and builds its roster store over a
separate, empty registry (`default_session_agent_rosters`, `no_coding_agents`). Only the builder `with_coding_agents` rebuilds the roster
over real agents, and no production code calls it. `roster_entry` finds no spec for the harness and answers two empty strings.

The `with_coding_agents` call in `runtime/telegram_wiring.rs` is another method, on the Telegram harness. It does not reach the session host,
so a daemon with a Telegram bot has the bug too.

How it came about:

| PR | Change |
|---|---|
| #791 | `mount_host.rs` installs the agents with `with_coding_agents`, as the 2026-11-02 changeset says |
| #830 | the agents become a parameter of `DaemonSessionHost::new`, and `mount_host.rs` drops the builder call as redundant. It was, then |
| #835 | the roster starts reading specs. Only `with_coding_agents` passes them on; `new` gets an empty registry. The bug starts here |

Reach: wire only. The Add-agent and create-session pickers show these values from the catalog, which reads the host's agents correctly.
Nothing in this repository reads the two fields of a roster entry today.

## Why no test caught it

- No test asserted `transport` or `permission_policy` of a roster entry, anywhere. The listing suites assert the catalog's fields of the
  same name (`headless_listing_acceptance.rs`), and the spec suites assert `transport_and_policy_wire_of_spec` on its own.
- The unit tests of `session_agent_roster.rs` build the store over `NoCodingAgents`.
- Many suites call `with_coding_agents` on their host, which the daemon does not. A roster assertion there would have passed.
- `host_registry_load.rs` does build the real daemon, but compares `launch_coding_agents()`, the field that is right.
- An empty registry is not refused. Both fields are documented as empty on a model row, so the wrong answer looks like a valid one.

## Dependencies

None. Base `master`.

Overlap with #1678 (n27b), a draft whose plan is not implemented yet:

| File | #1678 plans | This PR |
|---|---|---|
| `svc_host_builders/stores.rs` | the empty registry of `default_session_agent_rosters` becomes `NoCodingAgents` | the function takes the host's agents, so that line goes |
| `runtime/mount_host.rs` | fills `DaemonLauncherDeps.coding_agents` in `daemon_launcher_deps` | not touched |

This PR should land first. #1678 then drops its `stores.rs` step and its decision "The default roster keeps knowing no agent".

## Plan

- [x] Failing test: `packages/tddy-daemon/tests/session_agent_roster_wiring_acceptance.rs`, listed in `test_placement.rs`.
- [ ] `svc_host_builders/stores.rs`: `default_session_agent_rosters` takes the agents (`Arc<dyn CodingAgents>`) and passes them to
  `SessionAgentRosterStore::new`. Its `no_coding_agents` call and its doc comment go.
- [ ] `svc_host_builders.rs`, `DaemonSessionHost::new`: passes `coding_agents.agents_shared()`, before `coding_agents` moves into the field.
- [ ] `with_coding_agents` stays as it is: it replaces the agents, so it must rebuild the roster over the new ones.
- [ ] Run the new suite, `test_placement`, `host_registry_load`, `tddy-session-lifecycle` and the roster suites of `tddy-daemon-rpc`.

## Decisions

- **The fix is in `new`, not a `with_coding_agents` call in `mount_host.rs`.** A call there repairs this daemon and leaves a constructor that
  takes the agents and ignores them for the roster, so the next caller repeats the bug. It would also hand over the same registry twice.
- **The test goes through `runtime::build` and the RPC roster, with no new seam.** It writes the session's record as attaching leaves it and
  calls `ListSessionAgents`, so neither a launched agent nor a hand-built host is involved.
