# 2026-12-19 — Fix free-prompting second-prompt flake in tui-testkit

**Type:** Bug Fix

- **What flaked:** `free_prompting_second_prompt_produces_new_response` in
  `packages/tddy-tui-testkit/tests/virtual_tui.rs` failed on CI re-run
  (PR #1231, run 49105634806).
- **Root cause:** after the second prompt the test waited on a hard-coded
  `tokio::time::sleep(Duration::from_secs(2))` plus a `wait_for_render`
  quiescence wait before counting `[Stub]` occurrences — neither waits on the
  observable condition (two stub responses on screen).
- **Fix:** new `TuiTestkit::wait_for_text_count(text, min_count, timeout)`
  helper in `packages/tddy-tui-testkit/src/tui_testkit.rs` polls the parsed
  screen every 20ms (same drain/parse pattern as `wait_for_text`) until
  `screen.matches(text).count() >= min_count`; the test now waits on
  `wait_for_text_count("[Stub]", 2, Duration::from_secs(10))`.
- **Assertions unchanged:** the `>= 2` stub-count assertion and the
  first-prompt assertions are exactly as before. No sibling test in
  `virtual_tui.rs` shared the sleep race (the only other sleep is the
  presenter poll-thread pacing, left alone).
