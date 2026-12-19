# 2026-12-19 — `tddy-session-driver --launch-script` carries no worktree scripts

**Category:** Future enhancement
**Source:** `packages/tddy-session-driver/docs/changesets/2026-12-19-session-driver-one-call-key-unlock.md`

A daemon start's one-call manifest carries the repository's **worktree script set** (#host-launch 5/5):
`launch_manifest::worktree_scripts_for_launch` reads it from the session's host roster record, keyed by
host id and `repo_key_for(<clone url>)`. The driver has no roster and no session record, so its
manifest always sends `worktree_scripts: []`. The start is then exactly a node-3 one-call start, and
the overlay into `<worktree>/.tddy/bin` goes unchecked live.

**Why deferred:** carrying the set means either reading a daemon's roster file (`--roster <session
dir>` plus a repository URL) or taking the scripts as files (`--worktree-script <path>`, repeatable).
Neither was needed to prove the remote-big start, and the stand-in tests already cover the overlay in
`tddy-agent-launch` (`host_launch_worktree_overlay_acceptance.rs`).

**Done when:** a driver start can name a worktree script set, its manifest carries it, and the
driver's acceptance suite checks that the script installed it into `<worktree>/.tddy/bin`.
