# 2026-12-24 — Bazel builds tddy-livekit and tddy-livekit-testkit against a pinned libwebrtc

`webrtc-sys`'s build script downloads a prebuilt libwebrtc from GitHub unless `LK_CUSTOM_WEBRTC` names one. Bazel now
pins the four host archives (`webrtc-a545de4`, the tag `Cargo.lock`'s `webrtc-sys-build` hard-codes) by SHA-256 and
hands the host's to the build script, so `tddy-livekit` and `tddy-livekit-testkit` build and test under
`scripts/bazel-acceptance.sh` without touching the network; `scripts/webrtc-prebuilt.test.ts` fails when the pin and
`Cargo.lock` drift. Re-enabled with them: the `tddy-screen-sharing`, `tddy-session-files` and `tddy-worktree-service`
unit tests that waited for `tddy-livekit`. The one test left out is `tddy-livekit-testkit`'s Docker integration test.
See [bazel.md](../bazel.md).
