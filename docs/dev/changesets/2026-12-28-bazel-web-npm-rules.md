# 2026-12-28 — Bazel builds the first web package, npm packages included

**Type:** Feature

- `tddy_web_package` (`bazel/web.bzl`) declares a web package's `:types`, `:code` and `:unit`. `tddy-react-commons` is the first one.
- `scripts/web-lockfile.ts` derives `pnpm-lock.yaml`, the lock Bazel reads, from `bun.lock`. `Generated code` checks that they agree.
- `scripts/bazel-host-registry.sh` makes every Bazel run of a host use its private npm registry, without a fallback.
- New check `Web tests` (`.github/workflows/bazel-web.yml`), not required. The Rust checks leave web targets out.
