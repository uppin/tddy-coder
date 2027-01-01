# 2026-12-31 — The ref-name rules are in the contract

**Type:** Refactor

- `refs.rs` moved from `api/` to `contract/src/`, so that the library `tddy-projects` can name the rules. `tddy-git:api`
  re-exports them; no caller changes.

Node n44 of `#flat-t4` (#1665).
