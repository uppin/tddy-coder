# tddy-git-exec-contract

Flat-dependency class: `contract`. The `GitProgram` value: the git executable somebody has already resolved.

A crate that spawns git takes a `&GitProgram` (or keeps one, as a constructor field) and builds its command with
`GitProgram::command()` (std) or `tokio_command()` (feature `tokio`). Nothing here reads the environment, searches `PATH` or
checks the file: which executable runs is decided by `tddy-git-exec`, whose `resolved_git_program()` the wiring side calls and passes down.

A value that outlives one operation may instead be handed a `GitResolver`, which answers which git to run each time one
is needed, so a selection that names no git is refused where git was wanted. `GIT_BIN_ENV` names the override variable for
a crate that passes the selection on to a process it starts.

Tests take theirs from `tddy_workspace_bins::git_stub::git_program()`.
