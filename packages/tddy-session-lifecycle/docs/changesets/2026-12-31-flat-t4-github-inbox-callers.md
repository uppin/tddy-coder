# 2026-12-31 — GitHub is handed to the trunk and pull-request watches

**Type:** Refactor

- `with_trunk_watch` takes a `TrunkGithub` (how to build the inbox, and the conditional transports);
  `with_account_identity_probe` gives the identity probe.
- `test_util` gains `a_github_never_read` and `NoSignInGitHub`.
- Rows `P293` and `P294` are cut.

Node n41 of `#flat-t4` (#1629).
