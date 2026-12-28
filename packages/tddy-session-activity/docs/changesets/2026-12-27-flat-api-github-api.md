# 2026-12-27 — The trunk polling rule moved here from tddy-github

**Type:** Refactor

- `TrunkPoller` — the trunk watch's polling rule, with `TrunkChange` (`Landed` / `Rewritten`) and
  `PollOutcome` — moved from `tddy-github`'s `trunk_feed` into this crate's `trunk_watch.rs`, its
  only user, and its `tests/trunk_feed.rs` suite moved with it. It reads the trunk through
  `tddy_github_api::api::trunk_feed`'s `TrunkFeed` trait and values, this crate's new interface
  dependency; the polling rule itself is unchanged statement for statement.
- Rows `P251` (`tddy-session-activity → tddy-github`) is cut from the flat-dependency allowlist and
  the interface edge replaces it; `tddy-session-lifecycle`'s wiring imports the poller from here.
- No behaviour change: the acceptance suites kept their assertions and stayed green.

Node n7 of `#flat-api` (#1462).
