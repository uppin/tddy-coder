# 2027-01-01 — A crate move re-points a caller's group of the moved module's items

**Type:** Fix

`use origin::module::{A, B};` in a caller was passed over by `move_module_to_crate` and
`move_cluster_to_crate`: no name in the group has the module in front of it, and the survey took that for a
name bound elsewhere in the file. The line kept the old path, its crate gained no dependency on the
destination, and `check --deep` reported nothing.

`crate_move::survey_reference` reads the whole path of a name in a group
(`use_group::path_in_its_group`). A caller's glob of the moved module is still passed over.
