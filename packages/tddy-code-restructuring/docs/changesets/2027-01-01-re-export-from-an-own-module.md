# 2027-01-01 — A re-export from a module of the crate itself names no other crate

**Type:** Fix

- In `pub use rpc_families::DaemonRpcFamilies;` the first segment was read as a crate, and a move of code
  or a test naming `origin::DaemonRpcFamilies` was refused: "names `rpc_families`, which … does not
  declare". A first segment that is a module of the file writing it, declared there or brought in by
  another `use`, is read as that module.
- `reexports::followed` (module moves) goes through the module to the defining crate.
  `module_home::defining_crate` (test moves) answers that the crate itself has the item, because the
  other crate need not have it at its root.
- `use async_trait::async_trait;` still names the crate.
