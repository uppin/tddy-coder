# 2026-12-10 — The batch-mode `GIT_SSH_COMMAND` a settled daemon git runs with

**Type:** Feature
**PR:** [#1193](https://github.com/uppin/tddy-coder/pull/1193) (`#key-unlock` 5/7)

Added `batch_mode_ssh_command(configured: Option<&str>) -> String` in `remote.rs`: the
`GIT_SSH_COMMAND` a daemon-run git operation runs with once its key is settled. A configured
`daemon.yaml` `git.ssh_command` keeps its own options and gains `-o BatchMode=yes`; with none
configured the command is plain `ssh -o BatchMode=yes` — so a key that is still not usable fails at
once instead of prompting. Used by the add-project and create-project clones' settled environment
and by the work-queue fetch's settled git.
