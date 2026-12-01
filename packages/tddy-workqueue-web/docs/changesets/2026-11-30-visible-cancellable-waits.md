# 2026-11-30 — PendingWaitsIndicator: the Work queue pane's pending waits

**Type:** Feature

`PendingWaitsIndicator` renders a count of pending waits with a dropdown listing each — what it
waits for (its watches, the kinds and sessions its calls pick), and since when — each with a
Cancel button that calls back with that wait's id. The component is general: any pane can mount it
over any session's waits; it knows nothing about orchestrators.
