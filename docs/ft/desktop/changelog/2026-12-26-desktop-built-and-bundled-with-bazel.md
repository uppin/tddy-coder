# 2026-12-26 — Tddy Desktop is built and bundled with Bazel

The production desktop binary is a Bazel target that embeds the `tddy-web` bundle at compile time, and
`scripts/bundle-desktop.sh` wraps it into the `.app`, `.dmg`, `.deb` and AppImage. `tauri build` and
`tauri dev` are gone from the repository; `./release --desktop` and `./desktop-dev` call Bazel (and
bun for the web bundle) instead.

See [tddy-desktop-tauri.md](../tddy-desktop-tauri.md).
