# 2027-01-02 — the RPC handlers are given the tool engine through ports (#flat-t4 85c)

`tddy-daemon-rpc` no longer names `tddy-tool-engine`. It names the engine's interface, contract and
session-tools library, and is given what runs the tools as three more ports of `SessionTools`: the
project-home tools (with the automation, metrics and LSP-root families), the reach of an orchestrator, and
typing into a terminal. Names and rules over names are in `tddy-tool-engine/session-tools`. The
`ExecToolService` adapter is in `tddy-daemon-rpc`.

**Cuts P151** (`tddy-daemon-rpc` to `tddy-tool-engine`).

One behaviour differs, on no program that is built: a host given no exec tools refuses a main's tool, an
orchestrator's read and a wake's typing by name, where the linked engine ran them.

## Decisions

- Hand moves (operator, 2027-01-02): no restructure engine and no rust-analyzer. `exec_tool_service.rs`,
  `exec_tool_entry.rs` and its unit test went with `git mv`; values, port traits, names and rules moved item
  by item.
- Deviation: some new files were first written with shell heredocs, and two `use` lines of `api/follow.rs`
  added with `sed`. Every moved item body in them was compared with its original before the originals were
  removed: they match, apart from doc links rewritten, paths qualified, and three reworded doc comments that
  were put back.
- One port runs the eleven tool families, with the host as one trait object, so the family is chosen in one
  place.
- Names and name rules go to the library, not behind a port: they are pure. `delivery_route` goes there too,
  because an interface holds no logic; one field of its input became whether the agent has a peer name.
- The service adapter moved to its one implementor, not its trait to the interface.
- A reach is an object, so its roots are resolved once per call.
- The ports are fields of `SessionTools`, so a host cannot run tools with part of them missing.
- The interface grows by about 1,100 lines and six dependencies, so its users build again when
  `tddy-worktree-service/api` changes.
- The interface does not depend on the session-tools library: `WatchStreamRequest`, `WATCH_KINDS` and
  `MAX_EVENTS_PER_WAIT` are in the contract.
- The engine's modules `use` what moved out of them, without re-exporting it.
- `provider_harness` and `models_agent` moved to `tddy-daemon-rpc`, their one caller.
- `project_home_start_target_acceptance` and `start_options_acceptance` moved to `whole/tool-tests`, because
  they run a main's tools on the real engine. #1739 moves them to `whole/worktree-tests`: whichever lands
  second reconciles.
- A wake's typing on a host with no exec tools has no test of its own.
