# 2026-12-31 — A Bazel retry no longer fails a test job whose tests passed

**Type:** Fix

- Bazel runs its command again by itself when the remote cache lost a file it counted on (`Missing digest`, then
  `retrying the build...`), and writes its event file from the start. `scripts/bazel-changed.ts` kept reading at its old
  offset, past the end of the new file, and ended with a `RangeError`.
- `discardTested` starts over with the file. It compares the file's first line, which holds the id of the run, so it
  also notices a new file that is already longer than what it had read of the old one.
- A test program that the retry links again is deleted again once its test is done.
