# 2027-01-01 — A move creates the interface it moves into

**Type:** Feature

`move_module_to_crate` and `move_cluster_to_crate` with `to` ending in `/api` and `name` create that
interface. Such a line made a Cargo crate inside the package.

- New module `crate_move/new_interface.rs`: the interface's build file, `lib.rs` and `mod.rs`, and the
  edits that make its crate have one (`has_api`, the re-export, the flat-dependency guard's list).
- `Skeleton` holds a list of files, created or changed, in place of a manifest and a root.
- `build_file::with_flag` adds `attribute = True` to a call.
- The build before an apply covers the package above an interface that does not exist yet.
