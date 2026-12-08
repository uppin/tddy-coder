# 2026-11-22 — A Coder-target resume takes ~2 minutes and shows no progress

**Category:** Future enhancement (found by `fix/coder-target-resume`, #998)
**Source:** `packages/tddy-agent-launch/src/opencode_cli_spawn/resume.rs` (`resume_cli_harness_session`), `start_steps.rs` (`place_slot_files_and_pointer`), `remote_agent_launch.rs`

A resume of a session whose agent runs on a Coder workspace took about 2 minutes on 2026-11-22
(the original start took about as long): it re-renders and re-places the hooks, settings, system
prompt and session pointer over some 25 `coder ssh` round-trips, each paying a connection set-up. It
does not redo the clone. The web UI shows nothing in that window, so an operator who clicked Resume
    10|sees no effect — which is how a double click launched two agents before #998 refused the second.

**Resolved here (#1181, `#live-truth` 2/5):** the visible half. A resume can now be streamed
(`StreamResumeSession`): it reports the tmux probe, the session files and the agent launch as
`StartPhase` steps, and every `coder ssh` call it makes as a `remote_call`, and the Resume toast lists
them as they arrive. The operator sees the resume in flight, step by step.

**What still remains — the batching half:** the resume still makes one `coder ssh` round trip per
step, roughly 25 of them per resume. Skipping re-placing files whose content is unchanged since the
start — batching the remote steps into fewer calls — is the remaining work; the streamed progress made
each visible call legible, not fewer.

**What would close it:** batch the resume's remote steps into fewer `coder ssh` calls (skip re-placing
files whose content is unchanged since the start), so a Coder-target resume takes round trips
proportional to what actually changed rather than to how many steps it runs.
