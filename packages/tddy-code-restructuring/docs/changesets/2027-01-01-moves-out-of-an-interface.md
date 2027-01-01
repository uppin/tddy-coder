# 2027-01-01 — A module moves out of an interface

**Type:** Feature

- `move_module_to_crate` and `move_cluster_to_crate` take a module of an `api/` directory. They refused one
  before, because it is not under its crate's `src/`.
- The dependencies of what moves are read from the interface's build file and the `Cargo.toml` of the crate
  around it, and declared at the destination: a crate, one the move creates, or another interface.
- An interface that goes on naming what moved lists the destination in its build file. The crate around it
  gains a dependency only when its own code names what moved.
