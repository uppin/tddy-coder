# 2026-12-22 — Bazel builds the service-client crates

Thirteen more crates build and test under Bazel: `tddy-accounts`, `tddy-build-docker`, `tddy-build-rust`, `tddy-build-typescript`, `tddy-github`,
`tddy-projects`, `tddy-remote-git-repo`, `tddy-session-sync`, `tddy-tui-testkit`, `tddy-github-inbox`, `tddy-session-tool-client`, `tddy-discovery`
and `tddy-work-queue`, with 137 test targets. Thirteen of the fifteen tests planned out for spawning a process or running git ran unchanged; one more (`bounded_queue_fetch`) runs once its
stub goes through the shared warm-up script writer. One stays out, with a TODO naming what closes it: it needs `tddy-workflow-recipes` on Bazel. Cargo, nix, `./test` and CI are unchanged.
