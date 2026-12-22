# 2026-12-22 — One place decides which git runs

A new std-only crate, `tddy-git-exec`, resolves the git executable: `git` on `PATH` unless `TDDY_GIT_BIN` names an executable file, in which
case that file runs, and a missing or non-executable one is an error naming the variable (no fall back). All 176 `Command::new("git")` sites
in `packages/*/src` (25 crates) now build their command through it, and a guard test fails on any new direct spawn. Production behaviour is
unchanged while the variable is unset. It is the switch the stub-git nodes of `#bazel-rust-2` use. See [bazel.md](../bazel.md).
