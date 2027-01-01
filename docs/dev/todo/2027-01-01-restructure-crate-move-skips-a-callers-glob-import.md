# A crate move leaves a caller that imports the moved module with a glob

**Status:** Open
**Recorded:** 2027-01-01

`move_module_to_crate` and `move_cluster_to_crate` with `reexport: none` do not re-point
`use origin::module::*;`. The server reports a reference at each item's name in the caller's body, where no
path is written, and none at the `*`. So the survey does not list the caller, its line keeps the old path
and `check --deep` says `no findings`. An apply fails its compile gate when the caller's package is one it
builds, and says nothing when it is not.

`crate_move::survey_reference` is where such a reference is passed over. It should re-point the glob that
binds the name, or refuse naming the file when it cannot tell which one does.
