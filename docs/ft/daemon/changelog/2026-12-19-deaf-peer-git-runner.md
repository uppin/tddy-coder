# 2026-12-19 — Remote git operations time out and never prompt

A remote that never answers — or an ssh that stops to ask for a passphrase at a terminal
nobody watches — no longer holds a daemon worker: every remote git operation runs in its own
session with batch-mode ssh and is killed with its process group when it outlives
`git.network_timeout_secs` (default 300 s). The failure names the bound
(`git fetch origin: no answer within 300 s — killed`). Key settling is unchanged: a locked
key still fails readably and is unlocked through the inbox flow, never a tty. See
[clone-ssh-passphrase.md](../clone-ssh-passphrase.md) § The daemon's own git.
