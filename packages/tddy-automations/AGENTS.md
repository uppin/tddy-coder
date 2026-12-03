# tddy-automations — the automations model, store and engine

## Mission

Holds what an automation is, keeps them per project on this host, and decides when they run and what
happens when a target is busy or stopped. Everything else — the tools, the delivery — belongs to the
crates above it.

## Toolchain

Rust workspace crate; `croner` for cron parsing (operator-approved 2026-12-02), `chrono` for local
time. Tests are in-memory or tempdir-based and name their own `now` — no wall clock, no sleeps.

## Key Dependencies

- `tddy-daemon-kernel` — none; this crate is standalone apart from serde/uuid/chrono.

## Architecture

- `store` is the one serialized state: per-project JSON, atomic rewrite, reload on open. It also
  holds the **automations clock** (`now_unix_ms` / `advance_clock`).
- `engine` is policy over that state and the `AutomationPorts` trait; it never delivers itself.
- `schedule` is pure: `next_run_after(trigger, after, anchor)`.

## Judgment Boundaries

**NEVER**
- Read a wall clock in this crate: every `now` is a parameter, so tests are deterministic.
- Add a second clock beside the store's — the tools anchor at the store's clock by design.
- Catch up missed runs: a run that came due while nobody acted is skipped, by contract.

**ALWAYS**
- Keep serde tags additive: a new `Trigger`/`Action` variant (n3) must not break old files.
- Keep every store mutation atomic (copy, write file, swap).
