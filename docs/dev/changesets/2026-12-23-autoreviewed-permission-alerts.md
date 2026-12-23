# 2026-12-23 — Telegram alerts only for prompts still waiting on a person after a grace period

**Type:** Fix

**Snapshot mode:** full

## Summary

Telegram no longer alerts for a permission or question prompt that the session's own harness
settles within seconds: the pending-question alert is held for a grace period and dropped if
the session moves on in the meantime, and sent exactly once if the prompt is still pending
when the period ends.

## Problem

A harness reports a permission request before its own policy settles it. Muse's hooks are
report-only (every hook returns empty stdout), so Muse Code's own Auto-review or allow-list
decision seconds later never reaches the daemon as a decision — likewise a Claude Code prompt
its orchestrator answers, or one answered quickly at the terminal. The daemon recorded the
pending question and published one `PendingQuestion` attention notification immediately;
Telegram (`TelegramDaemonHooks`) sent it at once, once per `request_id`, with no withdrawal.
A dozen escalated commands in one smoke test produced a dozen Telegram messages nobody needed
to act on. No hook payload carries a "settled by the harness" or "waiting on a human" signal —
that absence is the root cause, and no such signal is invented here.

## Technical Changes

- **`tddy-telegram-control`** — `TelegramDaemonHooks::alert_pending_question` now holds the
  alert instead of sending it. The hold is keyed by (session, request) and lasts
  `PENDING_QUESTION_ALERT_GRACE_PERIOD` (**15 seconds**, a named constant in
  `telegram_session_subscriber.rs`). A notification that settles the session's question while
  held — its tool running (`ExecutingTool`), a new turn (`Running` / `Started`), the turn
  finished (`Done`), the session ended, or the session active again — drops the hold, and the
  alert is never sent. Still held when the period ends, the alert is sent exactly once per
  request, rendered and routed (tracked chats first, else the broadcast list) as before.
  `wants_notification` additionally accepts a settling notification only while an alert for
  its session is held, so the channel can consume it; settling activity reaches no chat
  itself. `Done` still sends its own "finished this turn" message as before.
  `with_pending_question_alert_grace_period` is the seam tests drive the hold through.
- **`tddy-telegram-control` tests** — `tokio` gains the `test-util` dev-dependency feature so
  the grace period is driven by paused tokio time, never a real sleep.

Other alerts are unchanged: the generic `WaitingForInput` line, `Done`, agent-written
notifications and presenter elicitations keep their current timing. Presenter elicitations are
a separate keyboard surface and are not held.

## Acceptance Criteria

- [x] A permission settled before the grace period ends sends no Telegram alert
  (`a_permission_settled_before_the_grace_period_sends_no_alert`, paused time).
- [x] A permission still pending after the grace period sends exactly one alert
  (`a_permission_still_pending_after_the_grace_period_sends_one_alert`, paused time).
- [x] Existing question-alert behaviour (once per request, content, splitting, no follow-up
  "needs your input") still passes on the paused clock.
- [x] Scoped test + clippy green for `tddy-telegram-control` (`./test -p tddy-telegram-control`, all suites pass; `cargo clippy -p tddy-telegram-control --all-targets -- -D warnings` clean; `cargo fmt` applied).

## Validation Results

- Red: the settled-before-grace test failed on master (one HTML alert was sent); the
  still-pending test passed.
- Green: `./test -p tddy-telegram-control` all suites pass, including the six `question_alert_acceptance` tests on paused tokio time; clippy scoped clean; production lines of `telegram_session_subscriber.rs` 297 → 450 (under the 500 budget); no `packages/*/docs/code-issues/` record added.
