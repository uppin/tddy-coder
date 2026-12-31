# 2026-12-31 — The daemon builds what reaches GitHub

**Type:** Refactor

- `runtime/github_ports.rs` holds the stack tools' clients, the identity probe and the `TrunkGithub`, and
  the composition root attaches all three.

Node n41 of `#flat-t4` (#1629).
