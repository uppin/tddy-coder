# 2026-12-28 — The user's answer to a permission request is always recorded

- When a user answered a permission request the agent had handed to them, the answer could be missing from the
  conversation's update stream, and so from the activity pane. It happened when the agent finished, or asked its next
  request, before the waiting turn noticed the answer. The turn now records the answer first (`settle` in
  `tddy-coding-subagent`).
