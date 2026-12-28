# 2026-12-27 — The shell quoting is the ssh-key login-run library's

**Type:** Refactor

- `ssh_exec.rs`'s `shell_single_quote` is now a re-export of the `tddy-ssh-key` `login-run`
  library part's (`tddy-ssh-key-login-run`, once `tddy-core`'s by way of this crate); the
  crate's callers keep their `tddy_core::ssh_exec::shell_single_quote` path unchanged.
  Allowlist row `P346` (`tddy-ssh-key → tddy-core`) is cut, with its `MAY_STAY` line; the guard
  is green without it.
- No behaviour change: the quoting is character-for-character the same function, its unit tests
  moving with it.

Node n8 of `#flat-api` (#1463).
