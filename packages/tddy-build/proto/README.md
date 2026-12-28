# tddy-build-proto

Flat-dependency class: `contract`. The build protocol of `tddy-build`: the generated proto types — `BuildAction` (the engine↔plugin contract), `FileSet`, `OutputDecl`, and the cache types — and the string↔enum serde converters that let `BUILD.yaml` author them. It owns the build script, which an `:api` cannot have, and depends on no workspace crate; the `:api` of `tddy-build` re-exports `proto` from here.
