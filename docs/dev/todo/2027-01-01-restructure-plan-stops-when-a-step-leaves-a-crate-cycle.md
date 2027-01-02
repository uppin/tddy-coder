# A plan stops mid-way when one step leaves the workspace with a crate cycle

**Status:** Open
**Recorded:** 2027-01-01, PR #1694 (`#flat-t4` 68).

A five-step plan of crate moves passed `check --deep` and stopped while applying:

```
tddy-tools: the index daemon refused this run (Internal): rust-analyzer's answer was unusable: the server's settings
for this workspace could not be made again: rules_rust could not describe the workspace: bazel build failed and
produced no crate specs
```

The tree at that step had `cyclic package dependency: package tddy-core v0.1.0 depends on itself`: a facade the
engine left behind made the cycle that a later step of the same plan removes. The five steps were applied one at a
time, deleting the facade `pub use` lines and manifest edges by hand between them.

Two things to fix: `check` does not simulate the intermediate trees, and the refusal does not name the cycle.
