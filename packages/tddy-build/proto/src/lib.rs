//! The build protocol of `tddy-build`: the generated proto types — `BuildAction`
//! (the engine↔plugin contract), `FileSet`, `OutputDecl`, and the cache types —
//! and the string↔enum serde converters that let `BUILD.yaml` author them.
//!
//! A contract part ([`docs/dev/guides/flat-dependencies.md`](../../../../docs/dev/guides/flat-dependencies.md)
//! § Parts of a crate): it owns the build script, which an `:api` cannot have, and
//! depends on no workspace crate. The `:api` of `tddy-build` re-exports `proto`
//! from here; the engine and the plugins reach the types through it.

pub mod proto {
    #![allow(clippy::all)]
    include!(concat!(env!("OUT_DIR"), "/tddy.build.v1.rs"));
}

pub mod serde_helpers;
