# 2026-12-06 — The no-signing-identity refusal no longer names `github:`

**Type:** Feature

The `failed_precondition` text in `coding_agent_wiring.rs` stops naming `github:` — from the daemon
that arm is unreachable (the session identity, and so the signing tokens every coding agent's
credential is minted from, are unconditional now).
