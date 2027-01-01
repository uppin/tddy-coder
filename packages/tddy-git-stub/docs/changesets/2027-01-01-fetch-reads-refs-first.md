# 2027-01-01 — A fetch brings the commit its ref names

**Type:** Bug Fix

The tests' stand-in `git` copied the remote's objects and read its refs afterwards, in `fetch` and in `clone`. A commit
published in between left the copy with a ref to a commit it did not have, and the next command that used the ref failed.

`session_sync_livekit_acceptance` once stopped in CI with the message this gives: `git reset --hard refs/tddy/wip^ failed:
fatal: Cannot do hard reset with paths`. The daemon publishes the session's WIP commit while the syncer fetches, so the
race fits, but that run left no proof that it was this one.

Both read every ref first and copy the objects after, so what a ref names was stored before the copying began. Objects
another git is still writing are left out, and a copied object appears in the copy whole.
