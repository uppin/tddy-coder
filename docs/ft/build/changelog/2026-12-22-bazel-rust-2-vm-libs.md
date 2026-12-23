# 2026-12-22 — Bazel builds the VM and QEMU library crates

Six more crates build and test under Bazel: `tddy-build-qemu`, `tddy-build-buildroot`, `tddy-sandbox-qemu` and `tddy-vm-build` (each with its binary where it has one), `tddy-vm` and `tddy-vm-testkit`, with 41 test targets.
Fifteen of the twenty-five tests planned out ran unchanged. Twelve test files that start the host's `qemu-img` or `qemu-system-aarch64` stay out: Bazel's test sandbox does not have them on its `PATH`.
Passing the host's `PATH` in made the four sampled tests pass, so what remains is a decision about hermeticity, written down in the TODOs. The tests that boot a guest stay `#[ignore]`d, as under cargo.
Cargo, nix, `./test` and CI are unchanged.
