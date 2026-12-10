# 2026-12-10 — `tddy-tools git-ssh` wired as a subcommand

**Type:** Feature
**PR:** [#1191](https://github.com/uppin/tddy-coder/pull/1191) (`#key-unlock` 4/7)

Added the `GitSsh` subcommand to the CLI: it runs `tddy_tools::git_ssh::run_git_ssh` and exits with
its code, so git's `GIT_SSH_COMMAND="tddy-tools git-ssh"` asks the session's host to unlock the key
and then execs `ssh -o BatchMode=yes` with git's arguments.
