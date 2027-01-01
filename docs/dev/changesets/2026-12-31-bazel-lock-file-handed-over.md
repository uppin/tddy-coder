# 2026-12-31 — The lint and test jobs start from the compile job's Bazel lock file

**Type:** Fix

- **The compile job of `bazel.yml` puts `MODULE.bazel.lock` into the entry it hands on**, and every job that takes that
  entry copies it into its checkout before Bazel starts. Each of them used to resolve the modules and crates again.
- **About 40 seconds less in each of those jobs**, up to 13 in a run: fetching and analysing the workspace took 59 to 60
  seconds with the file, 99 to 103 without.
- **It is the run's own file, not one saved on `master`.** One made for an older `Cargo.lock` saved nothing, and about half
  of the commits on `master` change that file or another one the lock is made from.
