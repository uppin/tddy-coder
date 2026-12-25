# tddy-git-exec-contract

Flat-dependency class: `contract`. The `GitProgram` value: the git executable somebody has already resolved.

A crate that spawns git takes a `&GitProgram` (or keeps one, as a constructor field) and builds its command with
`GitProgram::command()` (std) or `tokio_command()` (feature `tokio`). Nothing here reads the environment, searches `PATH` or
checks the file: which executable runs is decided by `tddy-git-exec`, whose `resolved_git_program()` the wiring side calls and passes down.

Tests take theirs from `tddy_workspace_bins::git_stub::git_program()`.
