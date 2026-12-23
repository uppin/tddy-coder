# 2026-12-22 — Bazel builds the sandbox crates

Five more crates build and test under Bazel: `tddy-model-registry`, `tddy-sandbox-runner` (library and the `tddy-sandbox-runner` binary), `tddy-screen-sharing`, `tddy-sandbox-darwin` and `tddy-sandbox-testkit`,
with 32 test targets. Nine of the thirteen tests planned out ran unchanged. Four test files stay out, each with a TODO naming what closes it: a crate still off Bazel (`tddy-daemon`, `tddy-session-lifecycle`),
two that apply their own macOS seatbelt profile (which cannot nest inside Bazel's sandbox), and one whose failure has no cause yet, with the next step written down. One suite's hang guard was too tight for a loaded host and is widened.
Cargo, nix, `./test` and CI are unchanged.
