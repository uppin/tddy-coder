# Bazel workspaces

A workspace root holding a `MODULE.bazel` is a Bazel workspace (`rust_build::RustBuild`). There the
compile gates, the tidy, the dependencies a move declares and what rust-analyzer is told all come from
Bazel, and no cargo is run. Neither build system stands in for the other: a touched package with no
`BUILD.bazel` or `BUILD` is refused before anything is written.

## Which Bazel

`bazel::Bazel` names the program: the one a caller gives (`Options::bazel`, which a test fills with a
stand-in), else `TDDY_BAZEL`, else `bazel` or `bazelisk` on a fixed clean `PATH`. Every command carries
`--nohome_rc` (a different startup option would restart Bazel's server), runs in an environment holding
only `HOME`, `USER`, `LOGNAME`, `TMPDIR`, `TERM` and that `PATH`, and takes `USE_BAZEL_VERSION` from
`.bazelversion`.

## The check (`runner::compile_gate::build_check`)

- **Targets.** `//<dir>/...` for each touched package (`//...` for one at the root): every target of the
  package, those of a Bazel package nested in it (a contract's `api/`) among them.
- **Diagnostics.** The build prints and files rustc's own json
  (`--@rules_rust//rust/settings:error_format=json`, `rustc_output_diagnostics`,
  `--output_groups=rustc_output`). A failed action's diagnostics are on Bazel's stderr. A passing build
  prints nothing for an action it did not run again, so they are read from each compile's
  `<output>.rustc-output`, found with `aquery`; the number of compile actions sharing a crate root is the
  number of compilation units the tidy needs.
- **Every output is on disk afterwards** (`--remote_download_outputs=all`). Otherwise Bazel deletes an
  output it takes from a cache and leaves it in the cache. rust-analyzer loads the macro libraries among
  them from disk, and gives no hover without them.
- **`manual` targets** are left out of the query, as `build` leaves them out.
- **What was not compiled.** After a passing apply, a `query` lists the sources of everything the build
  compiles; each `.rs` file the run wrote that is not among them is named `not checked: …`. A test a
  build file excludes is the common one. The run succeeds: the file is named, not judged.

## Moves

- `crate_move::bazel_deps` mirrors into build files what a cross-crate move adds to manifests: `deps`,
  `proc_macro_deps`, `dev_deps`, `build_deps` of the package's crate rule (or of its `rust_test` /
  `cargo_build_script` for the plain rules). A workspace crate is named by its label; a registry crate by
  the label the crate the code left lists for it, and by nothing where the build derives it from the
  manifest. A created crate gets a `BUILD.bazel` calling the origin's rule.
- **An interface is declared by a build file alone.** `//packages/x/api` has no `Cargo.toml` and no
  manifest names it, so `crate_move::contract_crates` reads the `tddy_rust_api` labels of the origin's
  crate rule (`deps`, `dev_deps`, and its own `api` where the rule says `has_api = True`) and takes each
  crate's name from the `crate_name` of the call at the label. What the moved code names is added to the
  destination's `BUILD.bazel` under the same label — `deps`, or `dev_deps` when only tests name it —
  unless that file lists it already or it is the destination's own. No `Cargo.toml` is changed for one.
  A name the origin's manifest declares is read from the manifest and nowhere else. Where the origin has
  the interface through a crate that passes it on (`pub use tddy_host_service::peer_routing`, itself a
  re-export of `tddy_host_service_api::api::peer_routing`), the label comes from that crate's build file:
  the path dependencies are searched, near ones first. A glob re-export of an interface is not followed,
  because the walk does not read an interface's sources; the path stays at the crate with the glob.
- **An interface is a destination of its own kind** (`DestinationKind::Interface`). `Destination::read_in`
  reads a directory with a `Cargo.toml` as a crate, and one without whose `BUILD.bazel` calls
  `tddy_rust_api` as an interface; anything else is refused. The kind says where modules sit (beside
  `mod.rs`, not under `src/`), which file declares them (`mod.rs`), and the path before one
  (`crate::api::` inside, `tddy_x_api::api::` outside). `crate_move::interface_destination` writes what the
  move declares, in build files only:
  - what the moved code names goes into the interface's rule: a workspace crate or another interface in
    `deps`, a registry crate in `crates` or `proc_macro_crates`, one only tests name in `dev_crates`;
  - a registry crate is listed as the interfaces beside the workspace's members list it, because no
    manifest says whether it is a macro crate. Where they list two versions, the origin's requirement
    picks one. A crate no interface lists is refused;
  - a crate that names the moved module gets the interface's label in `deps`, unless it lists it or the
    interface is its own.
  A module that names the crate it leaves is refused with the paths, whoever still calls it: an interface
  depends on no implementation. So is one whose tests alone name a workspace crate, which the rule has no
  attribute for. A test binary does not move into an interface, which has no `tests/`.
- **An interface is an origin too.** `crate_holding` stops at a directory whose build file calls
  `tddy_rust_api`, so a file in `api/` belongs to the interface and not to the crate around it.
  `crate_move::interface_origin` stands in for the manifest it does not have (`manifest_of`):
  - the version, the edition and the line of each registry crate its rule lists come from the
    `Cargo.toml` of the crate around it. A registry crate the moved code names is refused when that
    manifest has no line for it, naming both files;
  - a workspace crate in `deps` becomes a path dependency, and another interface goes along by its label;
  - a caller in an interface makes that interface list the destination in `deps`, and changes no
    `Cargo.toml`. That is refused when only the interface's tests name what moved, because the rule has no
    attribute for a workspace crate that only tests use.
  A module inside an interface has a path that starts with `api` (`tddy_x_api::api::spawner`), and the
  walk over re-exports starts at its `mod.rs`.
- `crate_move::build_file` reads and edits a build file as far as that needs. It is not a Starlark parser:
  it tracks strings, comments and brackets.
- A test-binary move refuses a test the origin's build file names, and notes the settings that file gives
  every test ([test-binary-moves.md](test-binary-moves.md)).

## What rust-analyzer is told (`bazel::project`)

`BazelProject` is the launch's `RootSettingsSource` (`tddy-lsp`). Where a server starts in a Bazel root it
runs rules_rust's `discover_bazel_rust_project` and links the project inline (`linkedProjects`), drops the
project's `runnables` (rust-analyzer 1.94 rejects one rules_rust 0.75 writes, and the project with it),
turns `checkOnSave` off, and starts the server with `CARGO` and `CARGO_HOME` naming nothing. A project
whose standard library is missing leaves the server's health at `warning`, which the run refuses.

A server holds the description it was started with. After an operation that changes what is built (a
manifest, a build file, a new crate root), the next operation's resolution first has the settings made
again and, where they differ, goes on with a fresh server started with them (`LspClient::renew`,
`backends/rust/projection/renewal.rs`). The fresh one loads in that operation's own warm-up, as the run's
first server did. The old one is not told the new description instead: rust-analyzer gives back nothing it
has analysed, so a run of many operations would hold every description's analysis at once. It has ended
before the fresh one starts, so the two are never in memory together. A rehearsal writes nothing, so it
renews nothing. A test binary move asks the server nothing (`RefactorKind::asks_the_server`), so it does not
wait either: what the operations before it changed is described once, before the next operation that does
ask.

A server is replaced only by the registry that started it (`LspRegistry`), so whoever runs operations keeps
that registry for the whole run.
