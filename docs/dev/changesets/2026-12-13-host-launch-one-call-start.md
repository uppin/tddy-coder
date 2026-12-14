# 2026-12-13 — Start or resume a target session in one remote call

**Type:** Feature

A start or resume on a Coder or SSH target makes one remote call to the
host's installed `tddy-start-session` script instead of about 25 `coder ssh`
or `ssh` calls, and the start's streamed progress still names the steps as
they complete. The manifest is one JSON object — session id, worktree path,
slot files with contents (prompt, hooks settings, system prompt the argv
names), session files the argv names out of the session directory (rewritten
to the worktree's `.tddy/`), the session pointer, agent argv and environment,
and the roster's expected script hash — base64-encoded on the call's stdin
with an explicit byte length and end marker, proven through a real pty on the
Coder path. The gate runs before anything is placed: no cached script, no
installed hash, or a hash mismatch fails hard naming the explicit
`legacy_connect` retry; `legacy_connect` keeps the many-call path
byte-for-byte. Nothing falls back on its own. `legacy_connect` on
start/resume/streamed-resume protos (with TS regen and fixed exhaustive
initializers); refused without a target before anything is created.

This closes the batching half of
[2026-11-22-coder-target-resume-shows-no-progress](../todo/2026-11-22-coder-target-resume-shows-no-progress.md)
(deleted here): start and resume on a target now decide through the one-call
gate instead of unconditionally taking the many-call path.

Stack: `#host-launch` 3/5 (PR #1237, branch
`feature/host-launch/one-call-start`, base `feature/host-launch/install-probe`
#1236). Permanent state: `launch_manifest.rs` rustdoc (framing, gate,
dispatch); product note:
[2026-12-13-host-launch-one-call-start](../../ft/daemon/changelog/2026-12-13-host-launch-one-call-start.md).

Validation (scoped, on the final tree): `cargo fmt --check` clean; `cargo
clippy -p tddy-agent-launch -- -D warnings` clean; `./test -p
tddy-agent-launch` green — 708 passed, 0 failed across 41 suites (incl. the 8
one-call acceptance tests, the real-pty framing proof, and the real-`LocalShell`
script proof placing files byte-exact before the agent start). Full-repo green
is CI's job. No `code-issues` record is claimed or closed by this PR.

File-length gate (deferred, stack-stop): `launch_manifest.rs` is new at 531
production lines (0 → 531) and `harness_launch.rs` grew 356 → 594 — both over
the 500 budget, and this PR grew them. No split: n4/n5 also touch
`launch_manifest.rs` and the start/back-channel-adjacent files, so a rename
here cascades through their diffs. Deferred to a follow-up after the stack
lands. Staleness left behind on purpose:
`packages/tddy-agent-launch/docs/module-layout.md` still claims no production
file is over 500 — that sentence (and a `launch_manifest` row) is the same
follow-up's, in the same untouched file.

Deliberately not in the manifest (stays n5's / existing paths', not gaps):
tmux-ness is decided by the reference script n5 owns; the target login's
trust stays the host's; the hook log's git exclusion stays the script's
tailored behaviour; exit hooks and cleanup on stop/delete stay with the
session's stop and delete paths, which own the followers and the pointer from
the recorded session.
