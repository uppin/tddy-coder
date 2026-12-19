# 2026-12-19 — A tool call carries the daemon-renewed token file's token

**Type:** Feature

`#orch-git-ssh` 2/2 ([#1249](https://github.com/uppin/tddy-coder/pull/1249)).

- `session_token.rs`: `SESSION_TOKEN_FILE_ENV` (`TDDY_REMOTE_SESSION_TOKEN_FILE`) and
  `resolve_current_session_token(lookup, in_memory)`. `current_session_token()` sends the token that expires
  last of the file's and the in-memory renewal's (the file on a tie), and `TDDY_REMOTE_SESSION_TOKEN` only
  when neither exists; an unreadable file is logged and skipped.
- New workspace dependency on `tddy-github` for `SessionTokenVerifier::unverified_expiry`.
- Docs: [session-token-renewal.md](../session-token-renewal.md).
