# 2026-12-25 — presenter_integration passes under Bazel

`tddy-coder`'s `presenter_integration` failed four workflow tests under Bazel: the tests change
directory into their fixture repo before the workflow's first git call, so Bazel's
runfiles-relative `TDDY_GIT_BIN` resolved under the repo, where no stub git exists. The test
setup now pins `TDDY_GIT_BIN` to an absolute path before any chdir, and the test harness's
`absolute_program` falls back to the runfiles root when the working-directory join names
nothing. Production git resolution is unchanged. See [bazel.md](../bazel.md).
