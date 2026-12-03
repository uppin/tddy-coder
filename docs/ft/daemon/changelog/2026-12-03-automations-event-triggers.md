# 2026-12-03 — Automations are triggered by session events, and can stop or resume a session

**Type:** Feature · **PR:** #1098 (`#automations` 3/4)

An automation's trigger can now be a **session event**: one of a session's watch kinds — every kind
except the four high-volume or owner-only ones — optionally **delayed** (`delay_secs`, at most a
day) and **cancelled** by a later event of the same session (`cancel_on`, defaulting to
`became_active` for a `became_idle`-only trigger). With it the retired "stop main ten minutes after
it goes idle" is one automation. The actions gained **`stop_session`** (the stop `TerminateSession`
makes, acting as the target's OS user's GitHub identity) and **`resume_session`** (with an optional
message delivered once the agent has drawn); they run whatever the target's activity — a stop
deferred until idle is an event trigger, not a parked action — and a running target's resume records
`skipped {already_running}`. Watched sessions are held to the target's project rule; the daemon's
event feed now hands the engine every record the project log appends, not only `became_idle`.

An action still names its target explicitly; "the session of the event" as a placeholder target is
deferred (`docs/dev/todo/2026-12-03-automations-event-session-target.md`), as are cross-host targets
(`docs/dev/todo/2026-12-03-automations-targets-are-this-host-only.md`) and the web surface (n4).

Verification: the three acceptance suites written red for this change — 19 event-trigger, 4
lifecycle-action and 3 daemon-level tests — pass on the pushed head, as do the touched packages'
existing suites; `cargo clippy -p <pkg> -- -D warnings` and `cargo fmt --check` are clean on all
four touched packages.
