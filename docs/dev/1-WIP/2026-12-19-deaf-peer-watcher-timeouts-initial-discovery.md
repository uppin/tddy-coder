# Initial discovery — `#deaf-peer` watcher-timeouts

Companion of `2026-12-19-deaf-peer-watcher-timeouts.md`. Exploration 1 is the whole-streak discovery, copied in full.

## Exploration 1 — whole-streak discovery (2026-12-19)

**Date:** 2026-12-19 · **Base:** `master` @ `ae14b4c14` · **Temporary** — copied into each node's
`{slug}-initial-discovery.md` as Exploration 1, then deleted (never committed).

### Combined conclusions

Live symptom 2026-12-19: calls forwarded to `mantas-udoo-ros` failed with *"timed out after 30s:
the peer is in the common room but its RPC participant did not answer"* while udoo was under build
load; and (2026-12-12) this Mac's RPC participant went deaf for good after udoo (the SFU host)
rebooted. Four defects compound:

1. **Serve loop blocks on peer teardown** (item A). `LiveKitParticipant::run`
   (`packages/tddy-livekit/src/participant/serve.rs:19`) awaits `on_participant_disconnected`
   inline (l.233) → `ServerEngine::on_peer_disconnected` (`packages/tddy-rpc/src/server_engine.rs:207`)
   takes the `active_bidi_sessions` + `pending_multi_message` locks, then
   `PeerForwards::abort_all` (`packages/tddy-rpc/src/peer_forwards.rs:61`) aborts and **awaits
   every forward with no bound**. A forward stuck in a blocking syscall cannot be cancelled by a
   tokio abort, so the loop never reads `DataReceived` again. No watchdog notices.
   Existing harness: `packages/tddy-rpc/tests/server_engine_peer_disconnect.rs` (pure in-memory,
   test-driven streams). `run` is a recorded code issue (`complexity-participant-run.md`, 120
   lines, nesting 7, unclaimed) — any change must not grow it.
2. **Timeout text blames the wrong hop** (item B). `peer_forward_deadline_status`
   (`packages/tddy-daemon-kernel/src/peer_forwarding.rs:331`) says "timed out after Ns: the peer is
   in the common room but its RPC participant did not answer". The silent party was a third hop:
   udoo's `home_caller_confirmed_at_owner`
   (`packages/tddy-daemon-rpc/src/exec_tool/project_home_remote.rs:196`) spawns `ListSessions` to
   **every** other peer (`ask_every_peer_for_sessions`, l.162) and awaits the handles **in order**,
   each through `rpc_served_by_peer` with the full 30 s forward deadline — so one silent peer costs
   30 s and the caller's outer 30 s forward always fires first. `ExecuteToolRequest` carries no
   caller host; `RequestMetadata::sender_identity` (`packages/tddy-rpc/src/message.rs:53`) carries
   the forwarding participant's identity as a routing hint (never an authority).
3. **Daemon git network ops block async workers and can prompt on a tty** (item C — primary cause).
   `resolve_default_integration_base_ref_with_remote_and_ssh_env`
   (`packages/tddy-git/src/remote.rs:441`) runs `git fetch <remote>` with blocking
   `Command::output()` and no timeout. `resolve_chain_base_ref`
   (`packages/tddy-session-worktree/src/session_chain.rs:207`) calls the **ambient** variant
   (`GitRemoteSshEnv::ambient()`: no `BatchMode`, inherits the tty) from async handlers with no
   `spawn_blocking`: `ResolveWorkItemBase` (`packages/tddy-daemon-rpc/src/work_queue/branch_reads.rs:290`)
   and the start path (`packages/tddy-agent-launch/src/svc_pr_status_for_caller.rs:60`).
   `git_remote_command` (remote.rs:92) sets `GIT_TERMINAL_PROMPT=0` + null stdin but only adds
   `-o BatchMode=yes` when an agent socket was settled; ssh ignores `GIT_TERMINAL_PROMPT` and opens
   `/dev/tty`. Separately `CommitFlow::fetch` (`packages/tddy-work-queue/src/commit_flow.rs:101`)
   and `git_ops::fetch_ref` (`packages/tddy-work-queue/src/git_ops.rs:151`) build raw
   `Command::new("git")` with nothing — they run inside `spawn_blocking` (`read_flow`,
   `chain_health_reads.rs:126`) so they hold blocking-pool threads forever (22 hung fetches seen).
   `remote.rs` is 953 lines (over budget, no record yet) — new code goes in a new module.
   Already covered elsewhere: #1193 (`#key-unlock` 5/7) settles keys for fetch/push/sync through
   the host key gate; #1243 adds `tddy-tools git-ssh` (BatchMode) for **agent** sessions; open
   #1255 bounds the **start's** passphrase prompt by the start deadline. None of them bounds a
   daemon-side fetch in time, takes it off an async worker, or forces BatchMode on the ambient path.
4. **The codebase-connection watcher never sees a timeout** (item D).
   `LiveKitPeerForwarder::report_outcome` (`packages/tddy-daemon-livekit/src/livekit_peer_forwarder.rs:55`)
   records `on_unanswered` only for a `DeadlineExceeded` **returned** by the call, but
   `CommonRoom::forward_to_peer_within` / `open_relayed_stream` wrap the call in
   `tokio::time::timeout`, which **drops** the forwarder's future first — `report_outcome` never
   runs. Harness: `packages/tddy-daemon-kernel/tests/common_room_forwarding.rs` (fake
   `PeerForwarder`, paused time).

### Deferred-work cross-check (Step 2b)

| Record | Verdict |
|---|---|
| `packages/tddy-livekit/docs/code-issues/complexity-participant-run.md` | during — item A touches `run`'s disconnect arm; must not grow it (nesting fix needs a consented hand reshape — not claimed) |
| `docs/dev/todo/2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md` | answered for key settling (#1193); item C is the complementary "never block / never prompt on a tty" half — reference only |
| `docs/dev/todo/2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md` | unrelated to the bound; a C node routing the queue fetch through the hardened runner makes that path fail fast instead of hanging — reference only |
| `docs/dev/todo/2026-10-24-peer-forwarding-tests-use-livekit-below-the-binary-boundary.md` | during — new tests stay in-memory (fake `PeerForwarder`, in-memory engine), none add LiveKit |
| `docs/dev/todo/2026-10-18-livekit-docker-testkit-can-stall-the-event-loop-with-no-deadline.md` | unrelated (testkit) |
| `packages/tddy-daemon-rpc/docs/code-issues/oversized-file-exec-tool-ports.md` | not touched — B stays in `project_home_remote.rs` (475 lines; must stay under 500) |
| `packages/tddy-git/src/remote.rs` 953 lines, no record | C adds a new module instead of growing it; record the oversize at wrap |
| `packages/tddy-session-worktree/src/session_chain.rs` 543 lines, no record | C keeps growth ≤ a few lines |

### Exploration 1 — code read 2026-12-19

See conclusions above; files read: `tddy-livekit/src/participant/serve.rs`, `tddy-rpc/src/peer_forwards.rs`,
`tddy-rpc/src/server_engine.rs` (l.150–260), `tddy-daemon-kernel/src/peer_forwarding.rs`,
`tddy-daemon-livekit/src/livekit_peer_forwarder.rs`, `tddy-daemon-extensions/src/peer_forwarder.rs`,
`tddy-daemon-rpc/src/exec_tool/project_home_remote.rs`, `tddy-git/src/remote.rs`,
`tddy-session-worktree/src/session_chain.rs`, `tddy-daemon-rpc/src/work_queue/{branch_reads,commit_flow}.rs`,
`tddy-agent-launch/src/svc_pr_status_for_caller.rs`, `tddy-work-queue/src/{commit_flow,git_ops,chain_health_reads}.rs`,
PR #1255 body/files.
