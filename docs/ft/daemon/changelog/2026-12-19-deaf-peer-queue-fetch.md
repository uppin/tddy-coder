# 2026-12-19 — Work-queue fetches time out and never prompt

The work queue's own fetches — the commit-flow read's `git fetch origin
--prune --quiet` and the pull/rebase single-ref fetch — run through the bounded
remote-git runner: batch-mode ssh, no controlling terminal, killed with their
process group when they outlive `git.network_timeout_secs` (default 300 s). A
remote that never answers fails at the bound naming it, instead of holding the
read forever. See [clone-ssh-passphrase.md](../clone-ssh-passphrase.md) § The
daemon's own git.
