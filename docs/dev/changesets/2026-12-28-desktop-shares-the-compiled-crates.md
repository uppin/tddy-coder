# 2026-12-28 — The desktop app shares the compiled crates of the other programs

**Type:** Build

- **Before**, `tddy-desktop` was built for a Bazel platform of its own on Linux, because WebKitGTK 4.1 is not in the sysroot of the other programs. That gave the whole graph below it another configuration: the daemon and everything it uses were compiled a second time, in the snapshot's desktop jobs and in the checks of a pull request that reaches the app.
- **Now** only the link gets the other sysroot (`bazel/linux_desktop_link.bzl`; `link_flags` and `link_files` of `tddy_rust_crate`, in place of `platform`). With the release binaries built, 1,220 of the 1,526 compile steps of the production app are already done.
- The app needs the same libraries and glibc symbols as before (floor 2.35). The desktop platforms, toolchains and constraints are gone.
