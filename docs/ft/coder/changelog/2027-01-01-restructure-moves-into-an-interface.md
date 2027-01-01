# 2027-01-01 — `restructure` moves a module into an interface

`to` may name the `api/` directory of a crate, which has a `BUILD.bazel` and no `Cargo.toml`. The module's
files land beside the interface's `mod.rs`, its callers are re-pointed at `tddy_x_api::api::…`, and the
dependencies go into build files only. A module that still needs the implementation crate is refused, with
the paths that need it.
