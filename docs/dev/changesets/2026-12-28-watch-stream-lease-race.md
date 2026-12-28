# 2026-12-28 — The watch-stream lease-lapse acceptance test no longer races its wake

- `events_after_the_last_acknowledgement_return_to_answers_and_the_wake_once_the_lease_lapses`
  (`tddy-daemon-rpc`, `tests/project_home_watch_stream_acceptance.rs`) failed once under a
  three-build host load: the tool answer carried `[]` where `["req-2"]` was expected. The race was
  in the test, not in the lease code — the test left the orchestrator idle with its waking watch
  armed across the whole lapse window, so the wake, once the lease lapsed a legitimate carrier,
  could take the unacknowledged prompt before the tool answer did. The test now keeps the
  orchestrator mid-turn through the answer assertion, so the wake cannot deliver, and exercises
  the wake channel on the next prompt once the turn ends. A new forcing test,
  `a_wake_that_fires_once_the_lease_has_lapsed_takes_the_unacknowledged_prompt_and_the_answer_carries_nothing`,
  drives the wake-first interleaving deterministically; no production code changed.
- The rule the fix relies on, in the docs' own words: while a stream keeps calling, its events
  "ride on no tool answer and wake nobody. When the lease lapses, what was never acknowledged
  returns to both — handed once, by whichever of the wake or a tool answer acts first, and the
  other finds nothing"
  ([Project concept § Watching sessions](../../ft/daemon/project-concept.md#watching-sessions),
  where Delivery also says each event is "delivered once across all its watches and across
  concurrent calls" and the wake is "sent one turn carrying what its waking watches matched,
  instead of waiting for its next tool call"; and
  [2026-11-17 — An orchestrator streams its watches to a native monitor](../../ft/daemon/changelog/2026-11-17-watch-monitor.md):
  "the only duplicate possible is a printed-but-unacknowledged one … everything after the last
  acknowledged event returns to answers and the wake as if no monitor had run").
- Evidence: the only red was that single local failure under load (line 481, answer `[]` vs
  `["req-2"]`); a pre-fix 30-run measurement passed 30/30 — the race needs heavier load to show;
  the forcing test passes on master by design, because it pins intended behaviour (the other
  order); after the fix, the stream suite and the sibling wait-windows suite each passed 30/30
  (`--runs_per_test=30 --nocache_test_results`), and the scoped build, lint and flat-dependency
  guards were green.
