# tddy-fs-mem

Flat-dependency class: `library`.

`MemFs`, the in-memory adapter of the filesystem port (`tddy-fs-contract`): a data structure holding a tree of files, directories, socket entries and modes, with fault injection for the failure paths. It does no I/O and keeps nothing outside the value a caller owns.

`tddy-fs` re-exports it as `tddy_fs::MemFs`; tests of a module that may not depend on `tddy-fs` take it from `tddy-fs-testing`.
