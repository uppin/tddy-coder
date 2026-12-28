# 2026-12-28 — A story that does not build fails a check again

The static Storybook is a Bazel target, built and checked by **`Web build`** on every pull request that changes more than
documents. Every story file must be in the built site. `Storybook build`, a check of its own that was switched off, is gone.

See [build/bazel.md](../bazel.md).
