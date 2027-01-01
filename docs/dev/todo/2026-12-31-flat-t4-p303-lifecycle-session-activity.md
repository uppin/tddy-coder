# 2026-12-31 — P303: `tddy-session-lifecycle` still names `tddy-session-activity`

**Category:** Deferred from `#flat-t4` 70 (#1641)
**Source:** the plan of #1641; taken by node n81

**Status of what it builds on:** the records, subscriber, presenter-observer and codebase-watch ports are in
`tddy-session-activity/api` since #1641; `daemon-rpc` follows in 70b.

None of the code P303 needs comes from the PRs n81 waits for (n66, n73, n78, n80). What makes it more than a PR is its
suites:

- Without the row, `tddy-session-lifecycle` cannot build the session records or the activity service, not even in a test:
  the guard takes no new `T` row. Of its 119 suites (36,522 lines without comments) 78 start, list or delete a session or ask the activity
  service (27,086 lines, by grep), and so do 10 unit-test modules (3,605 lines). A double of the records would weaken them,
  so they move to tests-only wiring parts. At 10,000 lines a part, that is three or more parts.
- n81 cuts P290, P304 and P306 as well, whose suites are expected to be largely the same. Moving them once is cheaper.

What it does then, on top of 70, 70b and #1640:

1. **The service.** `ActivityPorts`, `AnswerWaitPorts`, `WantsSessionActivity`, `OrchestratorPresence` and
   `PEER_PRESENCE_TIMEOUT` go to the api; every field is an interface type or, after 70b, a port. A factory port there,
   `fn activity_service(&self, parts: ActivityParts) -> Arc<dyn LocalActivity>`, builds what `svc_activity_ports.rs` builds
   with the `with_…` methods. `LocalActivity` is `ActivityService` with its streams named, plus `record_transcript_line`.
   It takes the agents as `Arc<dyn CodingAgents>`, so #1640 has to land first.
2. **The watchers.** Ports for `TrunkWatcher` (`subscribe`, `step`), `PrWatcher` (`watched_repos`, `watched_prs`,
   `on_pr_changed`, `sweep`) and `CodebaseConnectionWatcher` (`settle`). `TrunkSource`, `PrSnapshotSource` and
   `SubscriberLiveness`, which the host implements, go to the api. `TrunkPoller` is a type the host makes: the factory of
   the trunk watcher takes the feed, the repository and the branch in its place.
3. **Rules.** The freeze watchdog (`FreezeWatchdog`, `FreezeVerdict`, `Observation`) is a state machine without I/O that its
   caller owns.
4. **Construction** of `HostSessionRecords`, the answers, the path access and the stores moves from `handler_state.rs` and
   `svc_host_groups.rs` to `tddy-daemon`. The suites of `tddy-daemon-rpc` that rely on a host's own records then need the
   support hook that #1637 and 70b use.
5. **Re-exports go** (`lib.rs`, `src/session_notifications.rs`): `tddy-daemon`, `tddy-desktop`, `tddy-telegram-control` and
   the suites name the owner. `username_for_uid` needs a home that `coding_agent_launcher.rs` may use.

