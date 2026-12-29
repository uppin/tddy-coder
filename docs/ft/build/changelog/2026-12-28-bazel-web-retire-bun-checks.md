# 2026-12-28 — One build for Rust and web

Bazel is the only thing that builds and tests the web packages on CI. The workflow `web.yml` and the scripts that ran the
suites with bun are gone. `bun install` stays for the dev servers and the Storybook.

See [build/bazel.md](../bazel.md).
