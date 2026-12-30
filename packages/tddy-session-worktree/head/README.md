# tddy-session-worktree head

`read_head_commit_on`: the commit a checkout is on, read from its files through the `Fs` port rather
than by spawning git. A **library**: one reading rule, shared by callers that may not depend on each
other, and re-exported as `tddy_session_worktree::git_head::read_head_commit_on`.

## Testing

The behaviour is covered against real git checkouts by
`//packages/tddy-daemon-livekit:session_activity_wiring_acceptance`.
