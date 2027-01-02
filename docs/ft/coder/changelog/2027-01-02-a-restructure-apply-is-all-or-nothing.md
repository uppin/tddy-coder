# 2027-01-02 — A restructure apply is all or nothing

`tddy-tools restructure apply` that fails leaves nothing behind. Whatever ends the run — a refusal, a result
that does not compile, a lost rust-analyzer, `^C`, SIGTERM — every file it wrote, the git index and the plan
file are put back, and the same plan can be applied again. Before, the operations already applied stayed in
the tree and the plan file was rewritten for them, so a failed plan had to be cleaned up and regenerated.

This includes the operations before a transactional group that fails, which used to stay applied.

An index daemon asked to stop during an apply's compile gate ends the build, undoes the apply and exits.
Before, it went on building until it was killed.

A process killed outright can undo nothing; its journal stays, and `--resume` continues the run.

Reference: [rust-code-restructuring.md](../rust-code-restructuring.md#all-or-nothing).
