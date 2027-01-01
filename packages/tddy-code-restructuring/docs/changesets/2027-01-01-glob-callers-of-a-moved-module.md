# 2027-01-01 — A crate move re-points a caller's glob of the moved module

**Type:** Fix

`use origin::module::*;` in a caller was passed over by `move_module_to_crate` and `move_cluster_to_crate` with
`reexport: none`: the server reports the names the caller's code uses, where no path is written, and nothing
at the `*`. The line kept the old path and `check --deep` reported nothing.

`crate_move::glob_callers` reads the globs from the text of every file that holds a reference to the module and
re-points the ones that resolve to it, in a group too. A glob inside the module's own group
(`use origin::module::{self, *};`) is refused, naming the file and line.

Resolves the backlog entry *A crate move leaves a caller that imports the moved module with a glob*
(2027-01-01).
