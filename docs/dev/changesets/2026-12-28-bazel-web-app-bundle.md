# 2026-12-28 — Bazel builds the dashboard bundle the desktop app and the releases ship

**Type:** Feature

- `//packages/tddy-web:dist` is a Bazel target: the rule `tddy_web_bundle` runs Vite once, as one action with declared
  inputs (`bazel/web.bzl`, `bazel/web-bundle-driver.mjs`). Before, bun built the bundle in a job of its own and Bazel
  refused to build the production desktop app without it.
- The production desktop app names the bundle as an input. The filegroup `//:tddy-web-dist` and its compatibility
  switch are gone.
- The release run builds the bundle in the job that builds the binaries; the job `Web bundle for the snapshot` is gone.
  `./release --desktop` and `publish.sh --build` take it from `scripts/bazel-web-dist.sh` and need no bun.
- The check `Web build` is back, in `bazel-web.yml`. It skips docs-only pull requests, as before.
- `scripts/bazel-affected.ts` leaves every Rust target that needs the bundle out of the Rust checks. Those are the two
  production targets of `tddy-desktop`.
- Compared with the bundle bun built: styles and fonts byte for byte the same; the script 2,839,827 bytes against
  2,839,834, the length of the build id. The build id is a hash of the sources, no longer a time, so two builds give the
  same files, in debug and in release mode.
- Closes the backlog entry "The `tddy-desktop` web check does not follow the tddy-web bundle it ships"
  (2026-11-07-desktop-check-does-not-follow-the-tddy-web-bundle): `Web build` rebuilds and checks the bundle on a web
  change, and the app depends on it in the build graph.
