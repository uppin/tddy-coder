# 2026-12-28 — Bazel builds the static Storybook

**Type:** Feature

`:static` builds the Storybook with `bundle/driver.mjs`, and `:every_story_is_in_it` compares its index with the story
files. `Web build` runs both. `.storybook/main.ts` turns Storybook's usage reporting off.
