# 2026-12-31 — The callers of `tddy-github` and its inbox are on their apis

**Type:** Refactor

- `tddy-agent-launch`, `tddy-daemon-rpc` and `tddy-session-lifecycle` name only `tddy-github/api`,
  `tddy-github/session-token` and `tddy-github-inbox/api`; `tddy-daemon` builds the REST clients, the
  inbox, its two transports and the identity probe, and hands them in.
- Allowlist rows `P17`, `P135`, `P136`, `P293` and `P294` are cut.
- Nothing is built by default any more: a host with no GitHub attached refuses a call that needs it,
  and an access given no probe refuses to derive a commit identity. The daemon attaches both.

Node n41 of `#flat-t4` (#1629).
