# 2026-12-26 — vm check waits for the build

**Type:** Fix

The `Cloudinit + nix + tddy` leg of `vm-tests.yml` waited an hour, total, for
CI's `Rust build` to publish the binaries it deploys. On #1426 the build sat
queued for a runner for 46 minutes and had been running for 17 when the hour
ended, and the check went red although nothing was wrong with the change.

The wait moves from the workflow step into `scripts/wait-for-rust-build.sh`,
tested by `scripts/wait-for-rust-build.test.ts` in CI's `Generated code` job,
and its hour now starts when the build stops being queued: a queued build is
waited for however long the queue takes (the leg's `timeout-minutes`, raised
to 350 for that leg, ends the wait), a build that has been running for an hour
fails, and an hour in which no run of the commit builds fails too. Which runs
are candidates and in which order, failing at once when the build failed,
waiting out a cancelled run for its replacement, and the `tddy-dist` download
are unchanged.

Docs: `docs/dev/guides/ci.md` (VM tests section).
