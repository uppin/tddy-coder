# 2026-12-06 — App debug tools — n1 `windows`

**Type:** Feature

`AppDebugToolsConfig` — the `app_debug_tools:` section of the daemon config (`enabled`,
`project_urls`), seeded with the canonical tddy-coder remotes (`CANONICAL_TDDY_CODER_REMOTES`) when
the key is absent and kept when `enabled` goes off. `DaemonConfig.app_debug_tools` is absent =
default: off, with the canonical remotes as the list.

Feature doc: [app debug tools](../../../../docs/ft/coder/app-debug-tools.md).
