# 2026-12-26 — The VM suites run with Bazel

`./vm-tests`, `./run-vm-testkit` and the VM workflow build and run the suites with Bazel, through
`scripts/bazel-vm-tests.sh`. A run that proved nothing fails: no test passed, a target ran none, a cached or
skipped result, or a number of passes other than the one `--expect` names. The workflow also runs the tests
that drive `qemu-img` and boot nothing.

See [tddy-vm.md](../tddy-vm.md).
