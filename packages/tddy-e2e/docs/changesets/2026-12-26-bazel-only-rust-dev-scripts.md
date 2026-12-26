# 2026-12-26 — The script contracts pin Bazel

**Type:** Test

`dev_script_contract` checks that the launchers build through `scripts/bazel-bins.sh` and that the `dev` set of
`bazel/binaries.tsv` covers every binary `install` ships beside the daemon. `askpass_helper_shipping` checks the
`test_bins` declarations of the suites that spawn `tddy-askpass`.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-dev-scripts.md).
