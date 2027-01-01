# 2027-01-01 — A fetch brings the commit its ref names

**Type:** Bug Fix

The tests' stand-in `git` copied the remote's objects and read its refs afterwards, in `fetch` and in `clone`. A commit
published in between left the copy with a ref to a commit it did not have, and the next command that used the ref failed.

That is how `session_sync_livekit_acceptance` failed now and then: the daemon publishes the session's WIP commit while
the syncer makes its first fetch, and the syncer stopped with `git reset --hard refs/tddy/wip^ failed: fatal: Cannot do
hard reset with paths`. Real git, which the syncer runs in production, has no such gap.

Both read every ref first and copy the objects after, so what a ref names was stored before the copying began. Objects
another git is still writing are left out, and a copied object appears in the copy whole.
