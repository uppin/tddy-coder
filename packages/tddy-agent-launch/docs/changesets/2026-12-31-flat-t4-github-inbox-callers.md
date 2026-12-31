# 2026-12-31 — A commit identity is asked of the probe the host gives

**Type:** Refactor

- `SessionAccountAccess` has no default probe: `with_user_probe` / `with_host_user_probe` give one, and
  a derivation with none answers `IdentityError::DerivationFailed`. Token-only resolution is unchanged.
- Session-token types come from `tddy-github-session-token`; the dependency on `tddy-github` is gone
  (row `P17`).

Node n41 of `#flat-t4` (#1629).
