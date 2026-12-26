# 2026-12-25 — Twelve more crates take the git program from their caller

Agent launch, projects, session activity, agents, files and split, the spawn worker, the tool engine, the work queue, the
workflow recipes and the worktree service take `GitProgram` (or a `GitResolver`) from their caller instead of depending on
`tddy-git-exec`, so twelve flat-dependency allowlist rows are gone (586 → 575 `P` rows, 68 → 67 `T` rows).

`TDDY_GIT_BIN` keeps its meaning: unset is `git` on `PATH`, set must name an executable file. A value that does not is now
refused when the daemon or Tddy Desktop starts, rather than at the first git command.
