# 2026-12-27 — A ref being written is not listed

**Type:** Bug Fix

The tests' stand-in `git` wrote a ref through `<ref>.tmp<pid>` inside `refs/`. Another stub git that listed the refs
at that moment took the file for a ref: it failed with `fatal: bad ref content in …/wip.tmp34373`, or listed it. That
turned `master`'s `Rust LiveKit e2e tests` red on 213c07475 (`session_room_livekit_acceptance`: the daemon publishes
the session's WIP ref while the test lists `refs/tddy/`).

The temporary file now ends in `.lock`, as git's own does. The listing already skipped that ending.
