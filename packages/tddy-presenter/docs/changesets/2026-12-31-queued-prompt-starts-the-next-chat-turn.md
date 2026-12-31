# 2026-12-31 — A prompt queued during a chat turn starts the next one

**Type:** Fix

The inbox was emptied only on `WorkflowComplete`. The free-prompting recipe never completes: after each turn it waits for the next prompt (`ClarificationNeeded` without questions). The agent's text is on screen before that wait begins, so a prompt sent in between went to the inbox and stayed there.

`on_clarification_needed` now answers an open wait with the oldest queued prompt, after the mode broadcast, so the views see the turn end before the next one starts. `take_queued_prompt` in the parent module is shared with `on_workflow_complete`. A clarification with options still leaves the inbox alone.

**How it was found.** `//packages/tddy-tui-testkit:test-virtual_tui` (`free_prompting_second_prompt_produces_new_response`) failed on master in Bazel run 53043489357: the second `[Stub]` answer never came. The unchanged code failed 4 of 100 local runs with the same message, and failed when the gap before the wait was widened to 300 ms; the fixed code passes with that gap. The test itself is unchanged.

**Tests.** `presenter_impl/queued_prompt_delivery.rs`: delivery at the end of the turn, one prompt per turn in order, a later prompt stays behind the queue, and a question with options is not answered from the queue.

See [architecture.md](../architecture.md).
