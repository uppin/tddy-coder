# 2026-12-31 — The daemon's RPC handlers read session activity through ports

**Type:** Refactor (#1642, `#flat-t4` 70b)

- The `tddy-session-activity` api holds the ports of the watches, waits, inbox, project notification
  log, relay, answers, path access and pull-request watch; its `rules` hold the values that name no
  interface type. The session host hands the ports out, and `tddy-daemon` builds
  `LoggedSessionWatches` from the watch store and the log it opens.
- `work_queue_activity` and `lsp_roots` moved to `tddy-daemon-rpc`, their only user.
- `tddy-daemon-rpc`'s Bazel targets name the api and the rules only. Its suites that open the real
  stores are in `tddy-daemon-rpc/whole/wiring-tests`, on hosts built under the `session-stores`
  feature of the shared test support.
- A host with no notification bus or log now warns, naming the session, where a path-access notice, a
  work-queue change or an unreachable follow was dropped in silence.
- Allowlist row P144 is cut.
