# 2026-12-22 — Every test runs against a stub git

`tddy-git-stub`, a git CLI of our own, serves local repositories and worktrees: `init`, `config`, `add`, `commit`, `status`, `log`, `show`, `rev-parse`, `branch`, `checkout`, `switch`, the plumbing
commands, `reset`, `clean`, `mv`, `rm` and `worktree`. Its output is pinned against goldens recorded from real git. `./test`, CI and Bazel run every test with `TDDY_GIT_BIN` pointing at it, and a test
that needs remotes, diffs or merges says so with a marker until the stub grows that command. Three more crates' tests run on Bazel (`tddy-git`, two `tddy-agent-backend` files).
