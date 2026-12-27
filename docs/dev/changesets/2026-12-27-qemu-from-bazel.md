# 2026-12-27 — The VM tests and the Bazel check take QEMU from Bazel

**Type:** Architecture Change

On Linux the tests that need QEMU start the one Bazel provides (`//bazel:qemu`, the pinned prebuilts of
`rules_qemu`); on macOS nothing changes, because the module has no macOS binaries and the dev shell's QEMU
stays. flake.nix keeps `pkgs.qemu` for the app and the hand-run `./dev bazel test --config=qemu`.

- `scripts/bazel-qemu.sh` builds `//bazel:qemu` and prints its `bin` directory (`cquery --output=files`
  against `info execution_root`; this repository has no `bazel-bin` symlink). A failed build, an empty
  answer or a `bin` without `qemu-img` is an error, never a silent use of another QEMU.
- `scripts/bazel-vm-tests.sh` puts that directory first on the PATH it gives the tests, with the caller's
  PATH behind it (xorriso and ssh stay the shell's), after every argument check.
- `scripts/bazel-acceptance.sh` runs the `qemu-test` targets when `qemu` is among `--capabilities`, with
  the same skip checks as every other named tag; without it they are built and not run, as before.
  `scripts/bazel-capabilities.sh` maps `qemu` to xorriso, ssh-keygen and ssh, and the host's `qemu-img`
  on macOS only.
- The Bazel check installs xorriso and names `qemu`, so it runs the 81 `qemu-img` tests it only built
  before. That check is not a required one yet; until it is, cargo's `Rust tests` still guards them.
  [TODO narrowed](../todo/2026-12-26-bazel-shards-have-no-count-of-the-qemu-img-tests.md): nothing
  notices there when the count shrinks.
- Skill lesson 91: a prebuilt tool that finds its data beside its own executable needs a copied
  installation, not a symlink to the binary.
