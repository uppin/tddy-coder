# 2026-10-17 — Daemon git-over-SSH beyond the first clone cannot ask for a passphrase

**Category:** Future enhancement
**Source:** the clone passphrase prompt (2026-10-17)
**Status:** Open (unowned — `#1193` merged 2026-12-10; its wrap did not delete this entry)
**Lands after:** #1187 (`#key-unlock` 1/7), whose key loader it settles every daemon-run git operation with

- The clone passphrase prompt covers **only** the auto-clone in `ensure_project_available_for_start`.
  Fetch, push, worktree sync and the project coordinate handlers' clone
  (`packages/tddy-daemon-rpc/src/project/coordinate_handlers.rs:127,145,304,322`) run git over SSH
  without an askpass helper, so a passphrase-protected key that is **not** in the agent still hangs or
  fails there with no operator prompt.
- **Why deferred:** chosen in the planning interview to bound the change. Each caller needs its own
  answer to "who is the operator" and "how long may this wait", and several run without a person at the
  UI (background sync), where prompting is wrong and a readable failure is right.
- In practice the first clone leaves the key in the agent, so later operations by the same OS user
  usually succeed — the gap shows after an agent restart or on a host where the first operation was not a
  clone.
- Reuse: `clone_env` composes the askpass environment as a pure function; the other callers can adopt it
  once their operator and deadline questions are answered.
- **Answered 2026-12-03 for target sessions** (#1104, `#target-key` 3/3): a target start or resume
  whose key is locked and missing from the target's own agent asks the **session token's GitHub user**
  (`AskpassEndpoint::ask_operator`), waits at most the prompt TTL with at most three tries. The
  daemon-host git callers above are unchanged — each still owes its own operator/deadline answer.
- **Agent-tool starts and resumes ask too** (#1196, `#key-unlock` 7/7): a start or resume an agent
  tool made — the session it acts for named in `orchestrator_session_id` — asks the orchestrating
  session's owner through the inbox with the mid-session wait, instead of failing fast.
- **Resolved for the daemon host 2026-12-10** (#1193, `#key-unlock` 5/7): fetch, push, worktree sync and
  the coordinate clone each settle through the host's key gate — the caller asks (the worktree sync and
  the queue fetch with the mid-session wait, the clone with the at-start wait), and with no caller the
  operation fails readably. See `docs/dev/changesets/2026-12-10-key-unlock-daemon-git-key.md`.
- **Remains:** a work-queue schedule armed through the **work-queue tool** fires its merge or propagate
  with no settle — the gate cannot reach `DaemonStackTools` without growing the recorded oversized
  `work_queue_tools.rs`. Recorded with its fix in
  `docs/dev/todo/2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md`;
  this entry closes when that one does.
