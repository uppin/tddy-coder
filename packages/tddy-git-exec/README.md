# tddy-git-exec

The one place that decides which `git` executable runs. Every crate that spawns git builds its command with
`git_command()` (std) or `tokio_git_command()` (feature `tokio`); a guard test fails on any other `Command::new("git")` under `packages/*/src`.
A deep module does not depend on this crate: it takes a `GitProgram` (the contract part [`contract/`](./contract/README.md)) from its
caller, which resolves it with `resolved_git_program()`.

- `TDDY_GIT_BIN` unset: plain `git` on `PATH`.
- `TDDY_GIT_BIN` set: that executable. A relative path resolves once against the directory the process started in; a path that is
  missing or not an executable file is a `GitProgramError` naming the variable — never a fall back to `PATH`.
- The variable is read on every call, so a test that sets it for its own duration does not leak the change.

See `docs/dev/guides/bazel.md` § Which git runs.
