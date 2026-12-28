# 2026-12-28 — CI runs the rigs when a program they start changed

**Type:** CI

The rigs `coder`, `livekit` and `screen` set `e2e_rig = True`, which gives each of their tests the tag `e2e`. CI runs a
tagged test when its rig changed or a changed file is part of a program it starts. The LiveKit suite needs a server and
stays out of CI. See the
[cross-package entry](../../../../docs/dev/changesets/2026-12-28-ci-runs-the-e2e-rigs-of-a-changed-program.md) (#1498).
