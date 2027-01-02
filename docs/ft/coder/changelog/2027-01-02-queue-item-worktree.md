# 2027-01-02 — A work item shows its worktree, its size and whether it can be cleaned

A work item records the worktree its session works in — where it is, how large it is on disk and whether removing it
would lose anything (*in use*, *dirty*, *unpushed*, *clean and pushed*, *removed*) — and shows it as one signal, for
example *21 GiB · clean and pushed*. It is read when its session starts or ends, when a worktree is removed, cleaned or
restored, and once when the daemon starts; never on a timer. The worktree of a Coder-target session is not recorded.
See [pr-stacking.md](../pr-stacking.md).
