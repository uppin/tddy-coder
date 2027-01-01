# 2026-12-31 — The VM tests run once a night, in one job that builds what it installs

**Type:** Feature

- **`vm-tests.yml` runs at 01:23 UTC on `master` and by hand**, no longer on pull requests and pushes. It was disabled in
  GitHub on 2026-12-27, so nothing in CI booted a guest since. `#forcebuild` no longer starts it.
- **The result is a check on the commit, and one issue** that a failed run opens and the next green run closes
  (`scripts/vm-nightly-issue.ts`).
- **One job in place of four.** Each compiled the same tests for about eight minutes. Now Bazel compiles once and the
  suites follow one another; one that fails stops none of the others.
- **It builds the binaries it installs in the guest.** They came from the job `Rust build (shipped)` of `ci.yml`, which
  `scripts/wait-for-rust-build.sh` waited for. That job was switched off first, so the last run on `master` waited an
  hour and failed. The job, the script and its tests are gone: nothing else used them.
  `ci.yml` also loses its input `profile`, which only that job read.
  It was the last job of `ci.yml` that was switched off, so the input `disabled_checks` goes from that workflow too.
- **No nix.** `xorriso` and ssh come from Ubuntu. The removed job was also the only writer of the nix cache, which no
  longer exists; `snapshot.yml` no longer asks for it.
- Closes the backlog entry `2026-12-27-the-vm-checks-are-switched-off`.
