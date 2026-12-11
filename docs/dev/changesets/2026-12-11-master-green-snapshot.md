# 2026-12-11 — Master green again: snapshot packages and publishes

**Type:** Fix

Master's release run at `c9605b1d` failed in four places; the snapshot
pre-release therefore never published. Each failure is fixed at its cause.

## What changed

- **Snapshot package smoke (`GLIBC_2.39 not found` on Ubuntu 22.04).** Every
  shipped binary except `tddy-askpass` carries std's weak
  `pidfd_spawnp`/`pidfd_getpid` references, stamped `GLIBC_2.39` because the
  release set is linked inside the nix shell against glibc 2.42. The loader
  on the 22.04 floor (glibc 2.35) rejects the version outright. New
  `scripts/downgrade-weak-glibc.py` runs in both packaging jobs after
  `patchelf`: weak undefined references above the floor are made unversioned
  (old glibc binds them to 0, std takes its fallback; new glibc binds the
  default version), and the unused version-need is renamed to `GLIBC_2.17`
  with a corrected hash. Strong references above the floor remain a hard
  error. The same step also repoints `__isoc23_*` references (GCC 15's
  gnu23 header redirects, e.g. `__isoc23_sscanf@GLIBC_2.38` from the
  cmake-built native deps) at their classic symbols. The smoke loops now
  report every failing binary instead of stopping at the first
  (`tddy-coder`, alphabetically).
- **Snapshot desktop (`tauri build` outside nix).** Both desktop jobs'
  apt lists now name the tools the build shells out to beyond the WebKitGTK
  stack: `protobuf-compiler` (prost/tonic build scripts in `tddy-rpc` and
  `tddy-terminal-rpc`), `pkg-config` and `cmake` (made explicit instead of
  relying on the runner image), `libsoup-3.0-dev`,
  `libjavascriptcoregtk-4.1-dev`, `libgtk-3-dev`, `libdbus-1-dev`,
  `patchelf` and `libfuse2` for the AppImage stage. `snapshot-desktop.test.ts`
  pins the first three. The flake's `pkgs.cmake` addition (for the same
  aws-lc-sys build inside nix) is kept.
- **Rust lint** was fixed upstream in parallel (#1211 widened `st_mode`
  only under `cfg(target_os = "macos")`); this stack rebases onto it and
  carries no second fix for it.
- **Rust tests under `--cargo-profile release`.** Eleven test files located
  `tddy-acp-stub` through a literal `target/debug` join, so they panicked
  "not built" on master while passing on debug PR runs. They now use
  `tddy_workspace_bins::workspace_bin` (the profile-aware helper);
  `tddy-coder` gains the dev-dependency. `workspace-bin-paths.test.ts` now
  also forbids the two-step `target.join("debug/tddy-…")` shape that hid
  them. The `tddy-metrics` `cpu_time_does_not_go_backwards` test spins until
  a kernel tick is observed instead of assuming a fixed spin crosses one.
