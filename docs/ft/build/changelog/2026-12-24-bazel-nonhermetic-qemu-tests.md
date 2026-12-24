# 2026-12-24 — Bazel runs the qemu tests as separate non-hermetic tests using the nix qemu

#1314 built `tddy-build-qemu`, `tddy-vm`, `tddy-vm-build` and `tddy-vm-testkit` under Bazel; the twelve
tests that spawn `qemu-img` / `qemu-system-*` are `nonhermetic-test-*` targets of their own — tagged
`external` so their results are never cached, `no-sandbox` so the host's qemu, firmware and `/dev/kvm`
stay reachable, and run from the nix dev shell with `./dev bazel test --config=qemu …`, which forwards
the shell's `PATH` (`flake.nix` ships `pkgs.qemu`; Bazel fetches no qemu). A missing `qemu-img` fails
loudly; nothing skips. The acceptance runner builds those targets and reports that it did not run them.
The guest-booting production tests stay with `./vm-tests`. See [bazel.md](../bazel.md).
