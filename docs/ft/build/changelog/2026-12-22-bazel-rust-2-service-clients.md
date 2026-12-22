# 2026-12-22 — Bazel builds the service-client crates

Thirteen more crates build and test under Bazel: `tddy-accounts`, `tddy-build-docker`, `tddy-build-rust`, `tddy-build-typescript`, `tddy-github`,
`tddy-projects`, `tddy-remote-git-repo`, `tddy-session-sync`, `tddy-tui-testkit`, `tddy-github-inbox`, `tddy-session-tool-client`, `tddy-discovery`
and `tddy-work-queue`, with 136 test targets. Thirteen of the fifteen tests planned out for spawning a process or running git ran unchanged. Two stay out, each with a
TODO naming what closes it: one needs `tddy-workflow-recipes` on Bazel, the other a script writer that warms its stub before a timed call. Cargo, nix, `./test` and CI are unchanged.
