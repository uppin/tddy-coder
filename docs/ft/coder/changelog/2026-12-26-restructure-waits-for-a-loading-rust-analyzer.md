# 2026-12-26 — Restructure waits for a loading rust-analyzer

- A move on a cold server waits for it to load. It does not move code while leaving its callers on the old path.
- A rust-analyzer that exits fails the command at once and says how it ended.
- rust-analyzer is started with cache priming off, so a cold server cannot refuse a query for good.
- `restructure warm` takes longer (about 40 s on this repository) and leaves the next reference search fast. On a
  server nobody warmed, the first one takes about two minutes.

See [rust-code-restructuring.md](../rust-code-restructuring.md) and
[warm-code-intelligence-daemon.md](../warm-code-intelligence-daemon.md).
