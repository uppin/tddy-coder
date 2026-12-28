# 2026-12-28 — Bazel builds the web packages, npm packages included

**Type:** Feature

- `MODULE.bazel` resolves the npm packages from `pnpm-lock.yaml` (`aspect_rules_js` 3.6.1, `aspect_rules_ts` 3.10.1, TypeScript 5.9.3) and pins bun 1.3.11 by checksum; `bazel/web.bzl` declares a web package's `:types`, `:code` and `:unit` targets, every one tagged `web`.
- `scripts/web-lockfile.ts write` derives `pnpm-lock.yaml` from `bun.lock` and refuses an npm install script that `scripts/web-install-scripts.json` does not cover; `check` runs in `Generated code`.
- `scripts/bazel-host-registry.sh` points Bazel's npm downloads at the registry of `~/.npmrc`, with the public one blocked and no fallback; every Bazel runner names it.
- `tddy-react-commons` type-checks into declarations and runs its 29 test files under Bazel; the Rust checks leave the `web` targets out.
- New check `Web tests` (`.github/workflows/bazel-web.yml`): its own cluster, cache and queue; `master` saves the Bazel results and downloads, a pull request restores them.
