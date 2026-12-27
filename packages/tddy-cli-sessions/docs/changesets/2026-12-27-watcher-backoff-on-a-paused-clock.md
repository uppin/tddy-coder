# 2026-12-27 — The watcher's backoff is tested on a paused clock

**Type:** Bug Fix

The `a_watcher_backs_off_while_its_location_is_unreachable` test measured real time to assert the detach watcher's backoff gaps and failed under load (2 of 20 runs when 20 ran at once; "the second gap backs off from the first: [84ms, 51ms, 108ms, …]"). It, `unreachability_never_releases_into_live` and `a_location_reporting_gone_ends_the_detached_agent` now run on tokio's paused clock (`start_paused = true`, tokio `test-util` dev feature) and assert the exact cadence `WatchBackoff` promises: first probe 20 ms after the start, gaps 40, then the 50 ms cap, held. Loop runs of the whole unit binary at 36-way parallelism: before 2832 runs / 3 failed (all this test), after 2767 runs / 0 failed. Run alone the old test did not fail (5825 runs / 0 failed) — the failure needed the whole binary's load.
