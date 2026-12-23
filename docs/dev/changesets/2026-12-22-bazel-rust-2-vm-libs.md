# 2026-12-22 — Bazel: vm-libs

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 14/19 (`vm-libs`, #1314, stack `sibling-sources` position 7 of 10, on `feature/bazel-rust-2/sandbox-runner`)

- **6 crates on Bazel**, each a `packages/<crate>/BUILD.bazel` of one `tddy_rust_crate` call with `deps` and `dev_deps` from `cargo metadata`: `tddy-build-qemu`, `tddy-build-buildroot`,
  `tddy-sandbox-qemu` and `tddy-vm-build` (`bins` and `test_bins` for their binaries), `tddy-vm` and `tddy-vm-testkit`. They moved from `_OFF_BAZEL` to `_ON_BAZEL` in the root `BUILD.bazel`. No build script, no macro option added.
- **41 test targets, 12 test files left out.** The plan excluded 25 files; 15 passed as they were (`tddy-vm` 11 of 20, `tddy-vm-build` 2 of 3, `tddy-vm-testkit` 2 of 2). Left out: `tddy-build-qemu`'s `example_qemu_image`,
  `tddy-vm-build`'s `cloud_init_layer_parent_unit` and ten of `tddy-vm`'s, each because it starts `qemu-img` or `qemu-system-aarch64`, which the sandbox's clean `PATH` hides. `bazel test --test_env=PATH=…` made four sampled
  ones pass; that makes the result depend on the installed qemu, so it is the operator's call (lesson 52, and each TODO). `tddy-vm-testkit`'s TODO is deleted; three TODOs rewritten, one new (`tddy-build-qemu`).
- **One root file exported:** `install`, because `tddy-vm-testkit`'s `deploys_every_binary_the_install_script_requires` reads it; `test_data = ["//:install"]`.
- **List:** `bazel/acceptance/vm-libs.txt` (41 `test` lines, 8 `build`, 12 `excluded`). `scripts/bazel-acceptance.sh --all` passes (24 lists, 849 tests).
- **Stressed** (sandboxed, uncached, load 40-50): all 41 targets 5x and `tddy-vm`, `tddy-vm-build`, `tddy-vm-testkit` 20x: 0 failures. `fs_port` negative control on `tddy-vm` (a planted `std::fs::read` fails naming `src/lib.rs:109`, restored).
- **Rust changes:** none.
