# 2027-01-01 — `repoint_facade_imports` follows other crates' facades and takes test files

**Type:** Feature

- A path that goes through a `pub use` of a crate the package depends on (`mid::config::Settings`, where
  `mid` holds `pub use kernel::config;`) is re-pointed to the defining crate. One that cannot be, because
  the package does not declare that crate for example, is left as written and a note says why.
- A file under `tests/`, `examples/` or `benches/` may be anchored. Its own `crate::` paths stay, and a path of it
  that cannot be re-pointed is left with a note, also one through its own package's facade.
- A test-support file that a package below (`<crate>/whole/<part>`) compiles too, by `#[path]`, names only
  crates both packages have.
- An interface that only a `BUILD.bazel` declares may be named.

Faults fixed with it:

- two paths on one line were both written at the first one's place, which garbled the line;
- a path was re-pointed into the defining crate's private module (`kernel::hidden::Key` for
  `mod hidden; pub use hidden::Key;`), which does not compile;
- a name was taken for an item of the first module a facade passes on with a glob (`pub use model::*;`,
  `model` coming from another crate), whether or not it is there. The cross-crate moves read the same walk;
- a crate was named that the manifest declares and the package's `BUILD.bazel` does not list.
