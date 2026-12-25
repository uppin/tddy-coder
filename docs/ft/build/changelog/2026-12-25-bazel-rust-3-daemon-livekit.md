# 2026-12-25 — Bazel builds tddy-daemon-livekit and tddy-room-testkit

`tddy-daemon-livekit` (with a new `:api` holding its ports and values) and the test-only `tddy-room-testkit` build and
test under `scripts/bazel-acceptance.sh`. Two dead dependencies (`tddy-accounts`, `tddy-credentials`) are gone, and the
peer transport takes its types from `tddy-credential-sync`'s `:api`, so three allowlist rows are cut. Re-enabled with
them: `tddy-daemon-auth`'s unit and integration tests and `tddy-agent-launch`'s `session_git_identity`. See
[bazel.md](../bazel.md).
