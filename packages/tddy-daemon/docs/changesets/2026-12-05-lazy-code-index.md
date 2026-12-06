# 2026-12-05 — Session starts install no code-index observer

**Type:** Fix

`install_session_host` installs no worktree observer, so a session start loads no code index.
`tests/code_index_warmup_acceptance.rs` is `tests/code_index_watch_acceptance.rs`, holding the
`WatchCodeIndex` tests.

Cross-package record: `docs/dev/changesets/2026-12-05-lazy-code-index.md`.
