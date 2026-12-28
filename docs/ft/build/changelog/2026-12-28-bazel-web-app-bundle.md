# 2026-12-28 — Bazel builds the dashboard bundle the desktop app and the releases ship

The dashboard bundle is a Bazel target, `//packages/tddy-web:dist`. The desktop app embeds it and the releases ship it
from the same build as the Rust binaries, so making a release needs no bun. The same sources give the same bundle,
whose build id is a hash of them. The check `Web build` is back and builds it.

The Storybook bundle and the Cypress specs are not on Bazel yet.

See [build/bazel.md](../bazel.md).
