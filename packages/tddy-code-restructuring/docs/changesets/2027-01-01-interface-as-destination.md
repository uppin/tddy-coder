# 2027-01-01 — A module moves into an interface

**Type:** Feature

`move_module_to_crate` and `move_cluster_to_crate` take an existing `api/` directory as `to`. It was
refused: "`packages/x/api` is not a crate: packages/x/api/Cargo.toml could not be read".

- `Destination` has a `kind`, read from what the directory holds: a manifest, or a build file that calls
  `tddy_rust_api`. It decides where modules sit, which file declares them and how they are named.
- New module `crate_move/interface_destination.rs` declares what the moved code names in the interface's
  rule, and the interface in the crates that name the moved code. No manifest changes.
- The build before an apply covers the package a destination interface belongs to.
- `Overlay::record` keeps the text of a renamed file no edit changed, so a later operation of the plan can
  read it at its new path. A move into the interface of its own crate often changes no text.

An `api/` that does not exist yet is still refused.
