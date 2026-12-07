# Clicking a was-live or disconnected session reactivates it — PRD

**Date**: 2026-12-07
**PRD Type**: Enhancement
**Status**: 🚧 In Progress
**Streak**: `#live-truth` 5/5

## Affected Features

- The sessions drawer's selection and the session pane (`packages/tddy-session-web`): the dormant Agent tab, the Resume toast, and the project main entry.
- Consumes `StreamResumeSession`, `StreamEnsureProjectHomeSession` and the toast's progress list (`#live-truth` 2/5), and `SessionEntry.liveness` with its indicators (3/5, 4/5).

## Summary

Selecting a session that is not running but should be brings it back without a second click.

- **A `WAS_LIVE` session:**
  - The pane switches to it at once.
  - It immediately runs a streamed resume (`RESUME_MODE_RESUME`: re-attach if its tmux session lives, relaunch otherwise).
  - The Resume toast shows the progress.
- **An `UNREACHABLE` session:**
  - The pane switches.
  - It runs a streamed **re-attach only** (`RESUME_MODE_REATTACH_ONLY`), and the toast reads "Reconnecting…" with its progress.
  - On failure the toast names why (vault locked, host unreachable) and offers **Retry**.
  - The agent is never relaunched, because it may still run on its target.
- **The project main entry:**
  - The pane switches to the main at once.
  - It then runs the streamed ensure, with the same toast.
  - Today the entry resumes first and switches only afterwards, with nothing visible in between.
- **A `STOPPED` session** keeps today's behaviour: the toast offers Resume, and nothing starts by itself.

## Background

This is the operator's decision of 2026-12-07: sessions that were live before an app shutdown are visible, and are reactivated only when clicked, the way the main home is. While the reactivation runs, the session window has switched, and a Resume toast shows its progress.

## Proposed Changes

### What's Changing

- **The selection's activation** starts one reactivation per selection of a `WAS_LIVE` or `UNREACHABLE` session. A re-render or a listing refresh does not start another. Selecting another session cancels it, as the retry cycle is cancelled today.
- **The Resume toast's message and action depend on the state:**
  - "Resuming…" for a was-live session;
  - "Reconnecting…" for a disconnected one;
  - "This session is not running" with **Resume** for a stopped one.

  While a reactivation runs, the toast shows the progress list from 2/5. On failure it shows the error and a **Retry** button.
- **The project main entry** selects first, and then streams the ensure.

### What's Staying the Same

- What a resume or re-attach does on the daemon.
- A stopped session never resumes by itself.
- The resume retry cycle and the passphrase prompt (`#target-key`) still apply to a reactivation.

## Acceptance Criteria

- [ ] Selecting a `WAS_LIVE` session shows its pane at once and starts one streamed resume. The toast lists its steps.
- [ ] Selecting an `UNREACHABLE` session starts one streamed re-attach-only call. The toast reads "Reconnecting…", and on failure shows the reason and Retry.
- [ ] Selecting a `STOPPED` session starts nothing. The toast offers Resume.
- [ ] Selecting another session while a reactivation runs cancels its stream.
- [ ] Clicking the project main entry shows the main's pane before the ensure answers, and the toast lists the ensure's steps.
