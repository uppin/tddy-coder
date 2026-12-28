# 2026-12-28 — Bazel builds the static Storybook

**Type:** Feature

- `//packages/tddy-storybook:static` (`tddy_storybook_bundle` in `bazel/web.bzl`) is the static Storybook, built by
  Storybook's own `build` from the packages' code. The driver is `packages/tddy-storybook/bundle/driver.mjs`.
- `//packages/tddy-storybook:every_story_is_in_it` fails when a story file is missing from the built index: 98 stories in
  24 files.
- `Web build` builds both, beside the dashboard bundle, so a story that does not build fails it. The workflow
  `storybook.yml`, switched off since 2026-12-27, is deleted with its check `Storybook build`.
- The same sources give the same site in both compilation modes. The driver deletes `project.json`, which holds the time of
  the run, and makes Storybook's manager imports relative.
- Storybook's usage reporting is off (`disableTelemetry`), and the action may not use the network.
- `bun run storybook` and `bun run build` are unchanged.

The Storybook's end-to-end specs run on no check; a backlog entry says what they need.
