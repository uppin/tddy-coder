# tddy-fs-contract

Flat-dependency class: `contract`.

The filesystem port of `tddy-fs`, without an adapter: the `Fs` trait, `FsKind`, `FsMetadata`, the queries `first_existing_file` and `regular_files_in` over the port, and `AsyncFs` (feature `tokio`), which runs a port's operations on tokio's blocking pool.

A module takes `Arc<dyn Fs>` (or `AsyncFs`) from its caller and depends on this crate only. The adapters are `tddy_fs::DiskFs` and `tddy_fs::MemFs`; tests of a module that may not depend on `tddy-fs` take the same two from `tddy-fs-testing`.
