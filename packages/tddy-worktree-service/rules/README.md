# tddy-worktree-service-rules

What a caller of `tddy-worktree-service` decides without starting a process: session targets, the values of
git operations, losses and sizes, branch ownership, the primary checkout's claim, pack execution and the
`worktree-removed` record. Files are reached only through `&dyn Fs`. A library: it names no interface and
no deep module.
