# 2026-12-31 — A coder run is handed its session engines

**Type:** Refactor

PR #1627 (`#flat-t4` 54, first slice) takes `tddy-coder` off the implementations of `tddy-actions`,
`tddy-bsp`, `tddy-pty`, `tddy-session-catalog` and `tddy-tool-engine`, without a behaviour change. The
rows `P69`, `P81`, `P83`, `P441` and `P443` leave the allowlist.

- `tddy_coder::RunEngines` carries the task-registry factory, the action runtime, the tool host, the
  exec-tool engine, the PTY spawner, the session catalogs and a `SessionBuildServer`, a port of
  `tddy-coder` over the one BSP entry it mounts.
- `tddy_coder_cli::wire_engines` builds them for `tddy-coder` and `tddy-demo`. The build provider of the
  session catalogs is registered there, at startup.
- `SessionCatalogs` gains `populate`, which fills a catalog without registering it in the process.
- The suites that start a real shell or run a real tool live in `tddy-coder-cli/tests`.
- The assembly moved; `run.rs` stays in `tddy-coder`, because what is left in it is behaviour, which a
  wiring crate may not hold.

Durable reference: [the participant host](../../../packages/tddy-coder/docs/participant-host.md).
