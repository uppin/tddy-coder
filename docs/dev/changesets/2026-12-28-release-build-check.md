# 2026-12-28 — The check `Release build` builds what ships

**Type:** CI

- **Before**, the release binaries were built only by the switched-off jobs `Rust build (shipped)` and `Rust build (arm64)` of `ci.yml`, so nothing showed that the shipped programs still build with `-c opt`.
- **Now** the check `Release build` (`.github/workflows/release-e2e.yml`, "Release and e2e") builds them: on every push to `master` for both platforms, and on a pull request for x86_64 when the change reaches one (`scripts/release-scope.ts`, on the changed-code selection of `scripts/bazel-affected.ts`).
- The check keeps a results cache of its own beside the changed-code jobs' (`bazel-changed-v2-…-release-…`): master's entry, and a pull request's own. A failed run saves its results too, except on `master`.
- The snapshot's web bundle, packages and desktop bundles are built in the same workflow from those binaries, and the publisher (`.github/workflows/snapshot.yml`) takes everything from that one run. Both still run by hand only: a push to `master` publishes nothing yet.
- `ci.yml`'s `Rust build (shipped)` builds only the deployment set (`dist`) the VM tests install, and `web.yml` no longer uploads a bundle.
