# 2026-12-29 — `./release` builds the web bundle, unless `--headless`

**Type:** Feature

- `./release` now stages the `tddy-web` bundle at `packages/tddy-web/dist` (via `scripts/bazel-web-dist.sh`) right after the release binaries, so a plain release leaves everything `./install --systemd` picks up. Before, only `./release --desktop` built the bundle, and a systemd install after a plain `./release` failed its bundle preflight.
- New `./release --headless` builds only the binaries. `./install --systemd --build --headless` forwards it, and `./snapshot-mode build-local` uses it, since the snapshot set is binaries only.
- `--headless` with `--desktop` is refused: the desktop application embeds the bundle, so a desktop build cannot skip it. The `--desktop` order is unchanged — binaries, bundle, application — with the bundle now built once, in the shared step.
- `publish.sh --build` no longer stages the bundle separately; it takes the one `./release` builds.
- The missing-bundle message in `./install` now names `./release` (or `--build`) instead of a bun build.
- Guarded by `scripts/release-web.test.ts`, which runs `./release` against a fake Bazel in a copied checkout: the default run stages binaries and `dist/index.html`, `--headless` stages no bundle, `--headless --desktop` fails before Bazel runs, and the bundle is built once, before the desktop set.
