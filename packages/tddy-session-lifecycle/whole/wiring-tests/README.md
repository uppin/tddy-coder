# tddy-session-lifecycle-whole-wiring-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). The suites of `tddy-session-lifecycle` that
check what a real agent capture leaves on disk. `tddy-session-lifecycle` names only
`tddy-process-capture`'s api (`P594` cut); this part installs the implementation.

- `freeze_watchdog.rs`: the watchdog captures a session gone quiet mid-turn.
- `agent_capture_notification.rs`: a capture taken before a kill raises a notification naming it.
