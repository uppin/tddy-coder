# 2026-12-13 — The terminal viewport is restored across reconnects and reloads

A viewer who scrolled up to read earlier output keeps their place: the terminal remembers which
pane they were on and how far from the newest end they were reading, per terminal, in
`sessionStorage`. On a stream re-open or a page reload the position is restored — following the
tip lands live with nothing fetched; a scrolled-up position fills history and lands in the grey
history page at the remembered distance. A failed fill stays on live with the "Load earlier
output" affordance instead of a blank page.

Per-tab by design (no daemon persistence, no cross-device restore — declined by the operator,
2026-12-13). Distance from the end, not an absolute line, is what is remembered, so the restored
position means the same thing after a snapshot repaint or ring eviction.
