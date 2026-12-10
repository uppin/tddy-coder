# 2026-12-10 — The worktree sync settles a remote's key through a `GitKeyGate` port before its git runs

**Type:** Feature
**PR:** [#1193](https://github.com/uppin/tddy-coder/pull/1193) (`#key-unlock` 5/7)

Added `git_key_gate.rs`: the port the daemon's own git settles a remote's SSH key through.
`GitKeyGate::settle(os_user, destination, asking)` makes the key for `destination` usable on the
daemon host as `os_user` or refuses with the readable reason — the key, the host and the fix, never
a secret; `KeyAsking` says who may be asked: `Caller { operator, session_id, operation, wait }` or
`Nobody`. `settle_the_remote_key(gate, worktree, remote, os_user, asking)` resolves the remote's
configured URL (`remote.<name>.url`, before any `insteadOf` rewrite, the URL's port as `-p`) and
settles at once for a remote not reached over SSH.

`PushWorktree`, `PullWorktree` and the sync-state read settle before git runs
(`service/inspector.rs`): the caller whose token made the call is asked about the session, with the
mid-session wait — a push for `PushWorktree`, a fetch for the pull and the read (every one of them
fetches first). The remote settled is the branch's upstream's, or the publish remote when
unpublished. The crate owns the port only; the implementation over `tddy-ssh-key`'s loader is
`tddy-daemon-rpc`'s, because the OS-user shell lives in `tddy-spawn`, which this crate stays below.

`WorktreeServiceImpl::with_git_key_gate` installs the gate (`service/git_key_gate.rs`); the
recorded oversized `service.rs` carries only the field and its module declaration, per the
operator's allowance.
