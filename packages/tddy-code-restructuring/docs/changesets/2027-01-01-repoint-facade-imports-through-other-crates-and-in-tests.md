# 2027-01-01 — `repoint_facade_imports` follows other crates' facades and takes test files

**Type:** Feature

- A path that goes through a `pub use` of a crate the package depends on (`mid::config::Settings`, where
  `mid` holds `pub use kernel::config;`) is re-pointed to the defining crate. One that cannot be, because
  the package does not declare that crate for example, is left as written and a note says why.
- A file under `tests/`, `examples/` or `benches/` may be anchored. Its own `crate::` paths stay.
- An interface that only a `BUILD.bazel` declares may be named.

Two faults are fixed with it:

- two paths on one line were both written at the first one's place, which garbled the line;
- a path was re-pointed into the defining crate's private module (`kernel::hidden::Key` for
  `mod hidden; pub use hidden::Key;`), which does not compile.
