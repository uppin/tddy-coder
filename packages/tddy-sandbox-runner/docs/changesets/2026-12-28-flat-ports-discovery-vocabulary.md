# 2026-12-28 — The stale discovery dependency is deleted

**Type:** Refactor

- The `tddy-sandbox-runner` → `tddy-discovery` dependency is deleted from the BUILD file and the
  Cargo manifest: it was stale — only a comment in `host_relay.rs` named
  `tddy_discovery::roster`, and the comment now names the static roster the in-jail roster
  stream honours without the cross-crate reference.
- Allowlist row `P231` (`tddy-sandbox-runner → tddy-discovery`) is cut with its `MAY_STAY`
  line; the guard is green without it.
- File-length gate (measured): `host_relay.rs` measures 1,055 production lines (down from
  1,062), still over budget, and `run_host_relay_inner` is unchanged at 301 lines; both records
  carry the rows. Stack-shared with #1486, decomposition deferred to a follow-up branch.

Node p6 of `#flat-ports` (#1476).
