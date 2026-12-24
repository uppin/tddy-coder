# 2026-12-24 — Bazel: the qemu tests as separate non-hermetic tests

**Type:** Feature (build infrastructure)
**Branch:** `feature/bazel-nonhermetic/qemu-tests` (base `master`, not a stack node)

The twelve tests that spawn the host's qemu (`tddy-build-qemu`'s `example_qemu_image`,
`tddy-vm-build`'s `cloud_init_layer_parent_unit`, and ten in `tddy-vm` including
`vm_service_acceptance`) run as separate non-hermetic Bazel targets on top of #1314, which put
the four VM crates (`tddy-build-qemu`, `tddy-vm`, `tddy-vm-build`, `tddy-vm-testkit`) on Bazel
hermetically and left these files `excluded`; the guest-booting tests stay with `./vm-tests`.
This branch was rebased onto #1314's master before landing.

- **Macro:** `tddy_rust_crate(nonhermetic_tests = […])` — each listed `tests/*.rs` gets a
  `nonhermetic-test-<stem>` target tagged `external` (never cached), `no-sandbox` and `qemu`,
  and no hermetic `test-<stem>`. Default empty, so every earlier caller is unchanged.
- **Config and runner:** `--config=qemu` in `.bazelrc` forwards the dev shell's `PATH` and
  selects the `qemu` tag; the acceptance runner learned a `qemu-test` directive (builds the
  target hermetically, reports that it did not run it, names the dev-shell command). Bazel
  fetches no qemu: it comes from the nix dev shell (`flake.nix` ships `pkgs.qemu`).
- **Loud failure:** `tddy-vm`'s `build_image_acceptance` no longer skips when `qemu-img` is
  missing; it asserts. The other eleven already `expect` on the spawn.
- **Docs:** the three per-crate test TODOs from #1314 shrunk (converted files removed;
  `vm_library_acceptance` stays excluded), a "Non-hermetic qemu tests" section in
  `docs/dev/guides/bazel.md`, lesson 61 in the `migration-to-bazel` skill.
- **Checked (Linux arm64, radxa):** `scripts/bazel-acceptance.sh bazel/acceptance/vm-libs.txt` passes (the twelve built,
  reported not run). All twelve non-hermetic targets pass with the nix
  store's qemu 10.2.2 and `xorriso` on the forwarded `PATH`; without `qemu-img` on it,
  `nonhermetic-test-image_import_unit` fails with `qemu-img must be on PATH`. One hermetic
  failure was found and fixed: `tddy-vm-testkit`'s `recipes_unit` reads the repo-root
  `./install`, now exported at the root and taken as `test_data`. The full `--all` run is a
  macOS gate (this board hits known unrelated linux-sandbox failures), and cargo is CI's side
  (not run on this host by operator rule). bazelisk 1.28.1 was installed to `/usr/local/bin`
  because no `bazel`/`bazelisk` was on the runner's `CLEAN_PATH`.
