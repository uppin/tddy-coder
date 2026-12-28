# 2026-12-28 — Build plugins get a contract and an api

**Type:** Refactor

Gave the build protocol a contract part and the plugin vocabulary an interface, so the five build plugins no longer depend on the build engine.

`packages/tddy-build` gained three flat-dependency parts:

- **`proto/`** (`tddy-build-proto`, class `contract`) — the build protocol: the generated proto types (`BuildAction`, `FileSet`, `OutputDecl`, the cache types) and their serde converters, plus the build script that compiles them. A contract part because an `:api` cannot have a build script; it depends on no workspace crate.
- **`api/`** (`//packages/tddy-build/api:api`, crate `tddy_build_api`) — the interface: `BuildPlugin`, `LowerContext`, `PluginRegistry`, `BuildError`, `BuildMode`, `OutputKind`, the manifest types, `resolve_target_metadata` and the io helpers, re-exporting the protocol from the contract part. The implementation depends on it and re-exports it (`pub use tddy_build_api::api`), so `tddy_build::api::Type` is the same type for every caller and the engine's old paths (`tddy_build::plugin::BuildPlugin`, …) keep working.
- **`whole/`** (`tddy-build-whole`, class `wiring_tests_only`) — the plugins' `example_*` acceptance tests, which execute real builds: they drive the real engine with every plugin registered, over the fixtures under `whole/examples/`. A deep module may not depend on another deep module's implementation even in tests, so these live in a wiring part of their own.

`tddy-build-buildroot`, `-docker`, `-qemu`, `-rust` and `-typescript` switched their dependency from `tddy-build` to the build's api, in their Bazel `deps` and Cargo dependencies alike (their `Cargo.toml` keeps the `tddy-build` path only for `cargo metadata`, as every caller of an `:api` does); no assertion changed anywhere. The allowlist rows P54, P55, P56, P57 and P58 (the five plugins → `tddy-build`) were deleted from `allowlist.json` and from `MAY_STAY` of `guard_test.py`, which made the guard red until every edge was cut; the acceptance lists were pointed at the moved tests' `tddy-build/whole` labels. No behaviour change.

The flat-dependencies guide's Metrics and Allowlist sections no longer carry counts: `allowlist.json` and `MAY_STAY` are the only record of the rows, and a change names the rows it cut by id (operator rule, 2026-12-28).
