# 2026-12-22 — Bazel builds the session crates

Seven more crates build and test under Bazel: `tddy-daemon-sandbox`, `tddy-session-files`, `tddy-integration-tests` (a package of tests only), `tddy-bsp`, `tddy-demo-runner`, `tddy-session-activity` and `tddy-session-agents`, with 112 test targets.
14 of the 63 tests planned out ran unchanged; 49 test files stay out, each with a TODO naming its cause: 39 wait for `tddy-coder` to move to Bazel, three call the host's git directly, and six sandbox tests need a seatbelt profile of their own, the host's `rg`, a shorter temp path or a sibling crate that is not on Bazel yet. One serde_json key-order unit test is skipped.
Cargo, nix, `./test` and CI are unchanged.
