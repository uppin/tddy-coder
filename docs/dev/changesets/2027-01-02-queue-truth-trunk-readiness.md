# 2027-01-02 — The trunk's health and base freshness hold items

**Type:** Feature

**Packages:** `tddy-changeset-format`, `tddy-work-queue` (+ `api`, `rules`), `tddy-session-lifecycle`,
`tddy-daemon-rpc`, `tddy-daemon` (wiring), `tddy-workqueue-web`

- `tddy-changeset-format`: `WorkQueue.trunk` — `TrunkState` (branch, tip, red-since, observed-at) and `TrunkChecks`
  (`Green`, `Running`, `Red { failing }`).
- `tddy-work-queue-rules`: `trunk_state` — `next_trunk` (an unchanged reading is the kept state; red-since survives
  tips that stay red), `trunk_verdict`, `has_open_pr`, `trunk_signals` (`trunk.red`, `trunk.behind`, each cleared when
  it does not apply); `Hold::TrunkRed` in `evaluate_readiness`, and `trunk.red` among `hold_texts` (written by the
  trunk source, never by the holds sync); `schedule_trunk` — `evaluate_with_trunk` and `TrunkVerdict` (re-exported from
  `schedule`), a `trunk` merge condition (blocked red, waiting running or unread, met green); `pr_changes::listed_names`
  and `pr_has_ended`, `waves::is_merged`.
- `tddy-work-queue`: `QueueTrunkSync::refresh` over the `TrunkReadings` port (`TrunkReading`: branch, tip, checks, the
  items behind) — the queue's `trunk` through the store, each item's signals through the door; `TrunkRefresh` port.
- `tddy-session-lifecycle`: `QueueTrunkSubscriber` (bus trunk commits for the queue's owner); `queue_trunk` (child of
  `svc_trunk_watch_wiring`) — the host's `TrunkReadings` over the inbox, reusing the trunk watch's project resolution
  (`HostTrunkSource::trunk_of`), a tip with no runs reading *running*, behind from `mergeable_state`.
- `tddy-daemon-rpc`: armed schedules are evaluated with `evaluate_with_trunk` over the queue's `trunk`.
- `tddy-daemon`: `queue_sync/trunk.rs` — the `TrunkRefresh` port, the inbox's checks-at-tip hook in `queue_pr`, a read
  at start. Wiring only.
- `tddy-workqueue-web`: `heldReasons` counts `trunk.red`.
- Flat-deps rows 5 and 8 (`schedules/facts.rs`, `evaluate.rs`) had not landed: the schedule goes through today's
  files and adds no dependency edge.
- Verified on CI only (no local Bazel build or test: the host was near its disk floor).
