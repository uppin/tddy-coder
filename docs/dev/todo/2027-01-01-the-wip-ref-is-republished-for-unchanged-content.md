# 2027-01-01 — The WIP ref is republished for content that did not change

**Category:** Future enhancement
**Source:** `packages/tddy-git-stub/docs/changesets/2027-01-01-fetch-reads-refs-first.md`, seen in the log of every publish

The daemon publishes a session's uncommitted state again although neither its tree nor its `HEAD` changed. It happens in
two cases (`packages/tddy-daemon-livekit/src/session_room/poll.rs` and `poll/uncommitted.rs`):

- On a room's first tick: `seed_uncommitted_state` publishes, and `announce` publishes again in the same tick.
- When a file is written between a tick's measurement and its staging: that tick already publishes the new content, and
  the next tick sees the change and publishes the same content again.

`git commit-tree` stamps the commit with the current time. So the second publish is the same commit within one second, and
a new commit id once the clock's second has changed. The ref then moves for nothing, and a syncer that fetches at that
moment gets a commit with the same content.

It costs needless git work, and it made the window of the stand-in git's fetch bug wider. It breaks nothing by itself: real
git fetches a moving ref correctly.

**What would close it:** `publish_wip_ref` is skipped when the tree and the parent are the ones last published. The ref
must still be published again if it is gone, and a tick's delta must still be recorded.

Deferred because that change is in the daemon, and the PR that found it changes only the tests' stand-in `git`.
