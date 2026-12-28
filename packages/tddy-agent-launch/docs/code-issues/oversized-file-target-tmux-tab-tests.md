# oversized-file: target_tmux_tab/tests.rs

**Location:** `packages/tddy-agent-launch/src/remote_agent_launch/target_tmux_tab/tests.rs`
**Category:** oversized-file
**Detected:** 2026-12-12 — `/pr-wrap` step 3.5 file-length gate (#1222, `#term-buffer` 4/5); measured
by the gate's first-`#[cfg(test)]` count, which reads the whole file: the module is
`#[cfg(test)] mod tests;` declared in `target_tmux_tab.rs`, so every line is test code the gate's
production measure counts anyway
**Metrics:** **580 production lines** (493 after #1218) · budget 500 · 1.16× over
**Restructure:** not designed — this is a unit-test suite (the recording tmux + login-shell stand-in
harness and its scenarios), and the budget is a non-test-source metric; the repo's medicine for an
oversized test file is a `duplicate-tests`/`misplaced-tests` review, not a decomposition
**Status:** Open — grew 493 → 580 in #1222 (the main agent's tmux-command tests moved here from
`remote_agent_launch.rs`); not split: #1223 (`#term-buffer` 5/5) edits this same file — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-12 | 493 → 580 | #1222: the main agent's tmux-command tests and the recording tmux's `new-window` behaviour moved here. Not split: #1223 edits this file (stack rule); the `#term-buffer` sweep node acts on it after the stack lands |
| 2026-12-12 | 580 → 763 | #1223 (`#term-buffer` 5/5): five wait tests added (the re-attach's two, the bound warning, the main agent's, the agent tab's), five existing tests updated to expect the wait, the exact-string agent-tab test pinned, and the recording tmux answers `list-clients` with a stand-in `sleep`. Not split: the `#term-buffer` sweep node acts on it after the stack lands |
| 2026-12-28 | 763 → 763 | #1461 (`#flat-api` 6/9): the suite's `InMemoryShell` imports moved from the crate's `test-support` feature to the testing part (`tddy-remote-shell-testing`). Touched, unchanged; stays open |

## What would close it

After #1223 has landed, split the recording-tmux harness (the stand-ins and `run_with_a_recording_tmux`)
from the scenario tests — or move whole scenarios out if a review finds duplication. A split that
merely rearranges an all-test file does not serve the budget, which is why closing this is a review
question first.
