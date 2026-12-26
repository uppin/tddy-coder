---
name: migration-to-bazel
description: Playbook for moving a Rust crate of this workspace onto the host-only Bazel build that runs beside cargo — the tddy_rust_crate macro, adding a crate and its tests, excluding a test with a TODO, crate_universe annotations, the crates proxy, the caches shared across worktrees, and the acceptance runner — plus every lesson the #bazel-rust stack learned the hard way. Use when adding or changing a BUILD.bazel, MODULE.bazel, .bazelrc or bazel/ file, when a crate fails to build or test under Bazel, or when working a #bazel-rust PR.
---

# Migration to Bazel

Bazel builds part of the Rust workspace **beside** nix + cargo, on developer hosts only. cargo is the
build of record and CI runs no Bazel job. The reference for what is in place is
[`docs/dev/guides/bazel.md`](../../../docs/dev/guides/bazel.md); this skill is how to move a crate and
what has gone wrong before.

**Recording lessons is part of the job.** Whenever something in a Bazel PR is not fluent — a surprise,
a workaround, a dead end, a premise of the plan that turned out wrong — add it to
[§ Lessons learned](#lessons-learned) **in the same PR that hit it**, with the PR number.

## The aim

**All of this repository's code ends up under Bazel.** Operator goal, 2026-12-22. Today's exclusions —
protobuf codegen, LiveKit/webrtc, Tauri, VMs, `tddy-zed-extensions` (cmake), and every `excluded` test —
are a **backlog to burn down**, not a resting state. So:

- every TODO says what it would take to bring that crate or test onto Bazel; never "won't do";
- pick the split or seam that moves code toward Bazel, and add no new permanently-off-Bazel boundary;
- test migration started with `#bazel-rust` 12: `tddy-testing-commons` went on Bazel and its two sandbox
  modules moved into their own crates.

## The rules

- **Only a Bazel layer.** `MODULE.bazel`, `BUILD.bazel`, `.bazelrc`, `bazel/*.bzl`, the acceptance
  lists and scripts. Change Rust code only where Bazel genuinely needs it, keep cargo, nix, `./test`
  and CI green, and give every such change a cargo test of its own.
- **No CI job**, no workflow change, no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`,
  `./dev` or `.cargo/config.toml`.
- **What nix provides comes through Bazel**: the Rust toolchain from rules_rust, protoc from the BCR.
  Nothing on the acceptance path may resolve under `/nix`.
- **A crate whose third-party native build needs more than crate_universe annotations** leaves the
  acceptance list with a TODO, and the orchestrator is told at once.

## Moving a crate

1. **Write `packages/<crate>/BUILD.bazel`** — one `tddy_rust_crate` call:

   ```starlark
   load("//bazel:rust.bzl", "tddy_rust_crate")

   tddy_rust_crate(
       name = "tddy-foo",                      # the Cargo package name, dashes kept
       deps = ["//packages/tddy-fs"],          # workspace crates only, by label
       dev_deps = ["//packages/tddy-log"],     # workspace crates only the tests use
       crate_features = ["testing"],           # this package's features as cargo resolves them
       bins = {"tddy-foo": "src/main.rs"},     # [[bin]]s of a lib+bin package → bin-<name>
       excluded_tests = ["tests/spawns_git.rs"],
   )
   ```

   Third-party dependencies are **not** listed: `all_crate_deps()` reads them from the package's
   `Cargo.toml` through crate_universe. A bin-only package takes `lib = False` and one `bins` entry,
   and its binary is the package-named target.

2. **Find the cargo-resolved features** of the package (not just its defaults): a dev-dependency on
   itself with features, or another workspace crate enabling a feature, turns it on for the whole
   workspace under cargo's unified resolver.

   ```bash
   ./dev cargo metadata --format-version 1 | jq -r '.resolve.nodes[] | select(.id | contains("/tddy-foo#")) | .features'
   ```

3. **Targets the macro gives you** — `tddy-foo` (library), `bin-<bin>`, `tddy-foo-unit` (in-crate
   tests, `cargo test --lib`), `test-<stem>` per `tests/<stem>.rs`; files under `tests/<dir>/` are
   support modules compiled into every integration test.

4. **Write the acceptance list** `bazel/acceptance/<node>.txt`: a `build` line for the library and
   each binary, a `test` line for the unit target and each integration target, and an
   `excluded <test file> <todo file>` line for each test left out.

5. **Run it**, then everything earlier:

   ```bash
   scripts/bazel-acceptance.sh bazel/acceptance/<node>.txt
   scripts/bazel-acceptance.sh --all
   ```

   Then the crate's cargo gate (`./test -p <crate>`), and CI for the rest.

## Excluding a test

A test that needs a child process, a workspace binary (`CARGO_BIN_EXE_*`), docker, git, a sandbox, a
VM, LiveKit, or a crate not on Bazel is left out:

- `excluded_tests = ["tests/<stem>.rs"]` in the `BUILD.bazel` (the macro fails on a name that is not a
  `tests/*.rs` file);
- in-crate tests: `unit_test_skips = ["module::test_name"]` (passed as libtest `--skip`);
- the crate's TODO in `docs/dev/todo/` names every excluded file and why; the runner refuses an
  `excluded` line whose TODO does not name the file.

Never exclude a test without running it first, and never move a test back without running it.

## crate_universe

- `MODULE.bazel` lists **only** `//:Cargo.toml` in `crate.from_cargo(manifests = …)` with
  `cargo_lockfile = "//:Cargo.lock"`. crate_universe finds every member from the root and watches
  their manifests, so a crate's move needs **no** `MODULE.bazel` change.
- No `cargo-bazel-lock.json`: resolution comes from `Cargo.lock`, so Bazel cannot drift from cargo.
- A third-party build script that needs help gets a `crate.annotation(crate = "<name>", …)` in
  `MODULE.bazel` (`build_script_env`, `build_script_data`, `gen_build_script = "off"`,
  `crate_features`, …). Record why next to it. More than annotations → exclude and report.

## The crates proxy

Bazel does not read `~/.cargo/config.toml`, so neither half goes through the `:3080` proxy by itself:
resolution runs cargo in an isolated `CARGO_HOME`, and each crate is an `http_archive` on
`static.crates.io`. Downloads go through the proxy with a host-only downloader rewrite in the
uncommitted `user.bazelrc` (the exact files are in the guide, § The crates proxy): `rewrite` onto
`http://127.0.0.1:3080/api/v1/crates/$1` **and** `block static.crates.io`, so an escaped download fails
instead of bypassing the proxy. Never commit it. The checksums come from `Cargo.lock` either way.

To prove a change still downloads through the proxy (its log records only warnings, never a
successful fetch):

```bash
# every crate repo a target needs, force-fetched into an EMPTY repository cache
bazel --nohome_rc query 'deps(//packages/<crate>:all)' --output=package | grep -o '^@@rules_rust++crate+crates__[^/]*' | sort -u
bazel --nohome_rc fetch --force --repository_cache=$(mktemp -d) --repo=@@rules_rust++crate+crates__<a> --repo=…
# negative control: a config with only `block static.crates.io` must fail with
# "Configured URL rewriter blocked all URLs"
```

## Caches

`.bazelrc` gives every worktree on the host one **repository cache**
(`~/.cache/bazel-repository-cache`: the toolchain and every `.crate`, by checksum) and one **disk
cache** (`~/.cache/bazel-disk-cache`: action outputs and test results, garbage-collected to 10 GB /
30 days). A new worktree starts warm on both. The **output base** is per worktree: keep it while the
worktree is in use (the implementation worktree of a stack carries it from node to node), and run
`bazel clean --expunge` before deleting a worktree.

## The acceptance runner

`scripts/bazel-acceptance.sh` validates the lists, then runs `bazel build` and `bazel test` under
`env -i` with a nix-free `PATH`, `USE_BAZEL_VERSION` from `.bazelversion` and `--nohome_rc`. Its
output is noisy without a TTY; the result is the exit code and the last lines.

## Lessons learned

Newest last. Each: what happened, the fix, the PR.

1. **bazelisk older than 1.20 ignores `.bazelversion` beside `MODULE.bazel`.** It looks for a
   `WORKSPACE` file to find the root, so on this host (bazelisk 1.12) it ran the newest Bazel (9.4.0)
   instead of 9.3.3. The runner passes `USE_BAZEL_VERSION` read from `.bazelversion`; by hand,
   upgrade bazelisk or prefix the variable. (#1292)
2. **`~/.bazelrc` is read after the repository's `.bazelrc` and wins.** This host's imports a
   wrapper rc with `build --repository_cache=~/.bazelcache/http` (silently replacing the shared
   cache) and `startup --macos_qos_class=utility` (the server at background priority: the first
   fetch crawled). The runner passes `--nohome_rc`. A different startup option restarts the server,
   so stick to one style per worktree. (#1292)
3. **Runfiles are symlinks.** A test's data files are symlinks to the sources, and
   `DirEntry::file_type()` does not follow them: `tddy_fs::testing::production_code_in` — the
   `fs_port.rs` guard of 41 crates — saw **no** files and would have passed vacuously. Fixed in
   `tddy-fs` (a walk counts a symlink to a file as a file; directory symlinks are still not followed),
   with a cargo test. Any test that walks its own package must follow file symlinks, and a guard test
   should assert it scanned something. (#1292)
4. **`env!("CARGO_MANIFEST_DIR")` is a compile-time absolute path into a sandbox** that is gone when
   the test runs. The macro sets it, for test targets only, to the package path relative to the
   runfiles root (the test's working directory) and ships the package files as `data`. A crate that
   uses it at **compile** time in a non-test target (`include_str!(concat!(env!("CARGO_MANIFEST_DIR"),
   …))`) needs another answer — write it here when you meet it. (#1292)
5. **Only the root `Cargo.toml` belongs in `manifests`.** The plan listed every member, switching a
   crate's line when it moved; rules_rust says only the workspace manifest is required, and it
   watches the members itself. (#1292)
6. **`exclude` entries are not members.** Scraping `packages/…` lines out of the root `Cargo.toml`
   picked up `packages/tddy-build-rust/examples/workspace` from `[workspace] exclude`, and splicing
   failed with "manifests are not allowed to come from different workspaces". Use `cargo metadata`
   for the member list. (#1292)
7. **Bazel 9 globs fail when empty.** `glob()` defaults to `allow_empty = False`; a crate with no
   `tests/` subdirectory broke the macro. Optional globs pass `allow_empty = True`. (#1292)
8. **crate_universe does not use `~/.cargo/config.toml`.** The plan assumed its isolated `CARGO_HOME`
   copies the user's config (and with it the proxy's `replace-with`); it copies only the `cargo_config`
   attribute, so resolution reads crates.io directly. Dead end: `--repo_env=CARGO_BAZEL_ISOLATED=false`
   makes cargo-bazel fail with "Failed to locate crate indexes / Failed to get crate index config" on
   the replaced source. Left as is: one index read per resolution. (#1292)
9. **Crate archives come from `static.crates.io`, not the proxy's `dl` template.** Routed through the
   proxy with a downloader `rewrite` + `block` in `user.bazelrc`, proved by a forced fetch into an
   empty repository cache and a block-only negative control (§ The crates proxy). The proxy's own log
   cannot prove it: it logs warnings only. (#1292)
10. **`MODULE.bazel.lock` is ~5 MB with crate_universe** — the generated BUILD file of every crate.
    Committing it would go stale on every `Cargo.lock` change on master with no CI to refresh it, and
    each Bazel run would rewrite it in the working tree, so it is git-ignored and serves as a
    per-worktree cache. (#1292)
11. **The first resolution is minutes, and silent.** Without a TTY Bazel prints `Loading: 0 packages
    loaded / currently loading: packages/<crate>` for the whole toolchain download and crate_universe
    splice (~2 min splice, longer on a cold repository cache). Check `du -sh
    ~/.cache/bazel-repository-cache` growing before deciding it hangs. Any `MODULE.bazel` edit re-runs
    the splice. (#1292)
12. **A node plan written before #1292 still says "edit the crate's line in `MODULE.bazel`".** Lesson 5
    made that untrue: `manifests` holds the root `Cargo.toml` only, so adding a crate is a
    `BUILD.bazel` and nothing else. If a node doc's Responsibility lists `MODULE.bazel` lines, the doc
    is stale, not the build. (#1293)
13. **A passing `fs_port.rs`-style guard proves nothing until it has failed once.** Under Bazel the
    guard scans the package's runfiles, and lesson 3 showed that can be empty. After adding a crate
    that carries such a guard, plant a direct `std::fs::read("x")` in its `src/lib.rs`, run the guard's
    target (`test //packages/<crate>:test-fs_port`) and expect a failure naming `src/lib.rs:<line>`,
    then restore the file. #1293 did this for `tddy-limits` (exit 3, the planted line reported). (#1293)
14. **The runner wants a regular file.** `scripts/bazel-acceptance.sh <(printf …)` is rejected as "no
    such acceptance list: /dev/fd/12". A throwaway list for a negative control goes in a real file
    (the scratchpad, not the repository). (#1293)
15. **Features a dependent turns on are the crate's features under Bazel too.** `tddy-codegen` has no
    default features, yet cargo builds it with `tonic` because four other crates ask for it; its
    `BUILD.bazel` says `crate_features = ["default", "tonic"]`, read from `cargo metadata`'s resolve
    graph (step 2 of *Moving a crate*), not from its own `Cargo.toml`. crate_universe already
    resolves the optional `tonic` dependency from the same graph, so nothing else was needed. (#1293)
16. **A test that reads a sibling package needs it declared as data.** `tddy-usage`'s binding tests
    parse `CARGO_MANIFEST_DIR/../tddy-coding-agent-specs/specs/*.yaml`; under Bazel the sibling's files
    are not in the runfiles, so every such test failed with "No such file or directory" while the
    guards and the others passed. Pass `test_data = ["//packages/<other>:<filegroup>"]`: the files land
    at their package paths in the runfiles, where `CARGO_MANIFEST_DIR/..` finds them. A package with no
    `BUILD.bazel` yet cannot be labelled, so the minimum is a `filegroup` there (for
    `tddy-coding-agent-specs`: `//packages/tddy-coding-agent-specs:specs`); the node that moves that
    crate adds its `tddy_rust_crate` to the same file. Find these before running: `grep -rn
    'CARGO_MANIFEST_DIR' packages/<crate>/tests packages/<crate>/src | grep -n 'parent\|\.\.'`. (#1294)
17. **zsh runs these scripts, and it is not bash.** In a negative-control loop, `$c:test-fs_port`
    expands the `:t` history modifier (`//packages/tddy-logest-fs_port`), and an unquoted `$LIST` is
    one word. Write `${c}:test-…` and iterate over an array. (#1294)
18. **A dev-dependency that only an excluded test uses is left out of `dev_deps`.** `tddy-subagent-worktree`
    dev-depends on `tddy-task` and `tddy-tool-engine` (the latter not on Bazel), but only
    `tests/run_in_conversation_acceptance.rs`, an excluded test, imports them
    (`grep -ln 'tddy_task\|tddy_tool_engine' packages/<crate>/{src,tests}/*.rs`). Its `BUILD.bazel` lists
    neither, and the crate builds and its remaining tests pass. The TODO for the excluded test must name
    the missing `dev_deps`, so whoever re-enables it adds them. A bin-only package's `fs_port` guard
    scans `src/main.rs`, so its negative control plants the call there. (#1295)
19. **The native third-party builds needed no annotation; check the graph before planning one.** The plan
    flagged `ring` and `aws-lc-sys` (`tddy-actions`) and bundled SQLite (`tddy-metrics-store`,
    `tddy-semantic-index`) as the risky builds. crate_universe ran their build scripts with its generated
    defaults on this host, and their tests passed. `bazel query 'deps(//packages/<crate>)' | grep -oE
    'crates__(ring|aws-lc-sys|libsqlite3-sys)-[0-9.]+'` shows which native crates a package really
    pulls in. Annotate (`crate.annotation` in `MODULE.bazel`) only after a build script actually fails;
    an exclusion with a TODO is the next step after that, and goes to the orchestrator. (#1296)
20. **A self dev-dependency is a crate feature, and a zero-test `-unit` target is not an omission.**
    `tddy-remote-shell` turns on its own `test-support` feature for its tests through
    `tddy-remote-shell = { path = ".", features = ["test-support"] }` under `[dev-dependencies]`; Bazel
    has no such edge, so the BUILD says `crate_features = ["test-support"]` (cargo-resolved, as in
    lesson 15). The macro also declares `<name>-unit` for crates with no in-crate tests
    (`tddy-credential-sync`, `tddy-metrics-store`, `tddy-semantic-index`); they pass with zero tests and
    are left out of the acceptance list. (#1296)
21. **The plan's "switch the `MODULE.bazel` manifest lines" was lesson 5's wrong premise again.**
    `manifests` holds only the root `Cargo.toml`, so moving `tddy-rpc` changed no manifest line. What
    `MODULE.bazel` did gain is the protoc toolchain (lesson 22). (#1297)
22. **protoc is `toolchains_protoc` plus a four-line rule, and two things in `MODULE.bazel` look
    optional but are not.** `toolchains_protoc` 0.6.1 (BCR, published 2026-01-15) registers a prebuilt
    protoc per execution platform on its own; the root pins the protoc version
    (`protoc.toolchain(version = "v27.3")`) so a registry update cannot change it. The root also needs
    `bazel_dep(name = "rules_proto", version = "7.1.0")`, because `bazel/protoc.bzl` names
    `@rules_proto//proto:toolchain_type`, and `use_repo(protoc, "toolchains_protoc_hub")` to be able to
    `bazel query @toolchains_protoc_hub//...`. `//bazel:protoc` returns the toolchain's
    `proto.proto_compiler.executable` as one file, which a build script reads as
    `$(execpath //bazel:protoc)`. (#1297)
23. **A build script is one macro option, and its protoc must be proved to come from the toolchain.**
    `tddy_rust_crate(build_script = True, protoc = True)` declares `<name>-build-script`
    (`cargo_build_script`, `all_crate_deps(build = True)`, the package files as data) and adds it to the
    library's deps; the script runs in the package directory, so `proto/…` relative paths work as they
    do under cargo. Its build-dependencies (`prost-build`, `prettyplease`, …) compile in the exec
    configuration (`[for tool]`), about twelve seconds cold. The runner's `PATH` has no protoc, so a green
    build already says it is not from `PATH`; confirm it with `bazel aquery
    'mnemonic("CargoBuildScriptRun", //packages/<crate>:<crate>-build-script)' --output=text | grep -o
    'PROTOC=[^,]*'` (a path under `toolchains_protoc_hub.<platform>/bin/protoc`), and with a negative
    control: without `protoc = True` the build fails with "Could not find `protoc`". Both options
    default off, so earlier callers are unchanged (`--all` stayed green). (#1297)
24. **In-crate tests can need host tools too, and the plan only screens `tests/*.rs`.** The acceptance
    list excluded 77 of `tddy-code-restructuring`'s integration tests up front, but 21 of its 1,181
    in-crate tests (`runner::tidy::…`) run `cargo` and `rustfmt`, so `-unit` failed with
    `Io(Os { code: 2, kind: NotFound, message: "No such file or directory" })`. The fix is
    `unit_test_skips` with the 21 full test names (taken from the first failing run:
    `grep -E '^test .* \.\.\. FAILED'`), recorded in the crate's TODO under "In-crate tests skipped".
    Look before running: `grep -ln 'Command::new' packages/<crate>/src`. Skip by full name, not by a
    module prefix, so the module's passing tests keep running. (#1298)
25. **A `[[bin]]` whose source lives in another package is an `alias`, not a second compile.**
    `tddy-code-restructuring` declares `fake_lsp` with `path = "../tddy-lsp/tests/bin/fake_lsp.rs"`; a
    Bazel source cannot cross the package boundary, and the macro's `bins` takes a file of its own
    package. Its `BUILD.bazel` says `alias(name = "bin-fake_lsp", actual =
    "//packages/tddy-lsp:bin-fake_lsp")`, the same binary the owning package builds, so the acceptance
    label `//packages/tddy-code-restructuring:bin-fake_lsp` builds. The tests that launch it through
    `CARGO_BIN_EXE_fake_lsp` are among the excluded ones. (#1298)
26. **A cmake-driven native build is more than an annotation, and it takes the whole crate out.**
    Lesson 19 holds for `cc`-based build scripts (ring, aws-lc-sys, bundled sqlite), not for one that
    runs a host tool. `tddy-zed-extensions` → `tree-sitter` (feature `wasm`) → `wasmtime-c-api-impl` 36:
    its `build.rs` runs `cmake -P cmake/install-headers.cmake` and the runner's nix-free `PATH` has no
    `cmake`, so the build fails with `failed to spawn cmake: Os { code: 2, kind: NotFound }`. Closing it
    needs a hermetic cmake (BCR `rules_foreign_cc`, a new `bazel_dep`) wired in as `build_script_tools`,
    or a hand-written `conf.h` that has to track the crate's feature list. Neither is an annotation, so
    the crate has **no `BUILD.bazel`**, its list entries are gone, and its TODO says why; the dependents
    that reach it (`tddy-tools-cli`, `tddy-index-daemon`) are blocked the same way. Look before
    planning: `grep -n 'Command::new' $(bazel info output_base)/external/rules_rust++crate+crates__<crate>-<ver>/build.rs`
    for every crate in `bazel query 'deps(//packages/<crate>)'` that has a build script; the plan
    ("wasmtime/tree-sitter risk") named the right crate but guessed the failure was a compile. (#1299)
27. **A dev-dependency on `tddy-testing-commons` pulls the core/sandbox graph, and a feature a dependent
    turns on is a `crate_features` entry.** `tddy-changeset` and `tddy-session-actions` each have one
    test that imports it; those two tests are `excluded` (as lesson 18 does for an unused dev-dep) and
    `tddy-testing-commons` gets no `BUILD.bazel`. `tddy-changeset`'s `test-support` is turned on only by
    `tddy-session-worktree`'s dev-dependency, and `tddy-zed-extensions`'s `testkit` only by two other
    crates — lesson 15's rule, so `crate_features = ["test-support"]` sits on the owning crate. A package
    with no in-crate tests (`tddy-session-actions`) still has a `-unit` target; list it so the "no test
    target outside the list" query stays empty. (#1299)
28. **A `[[bin]]` that lives under `tests/fixtures/` is an ordinary `bins` entry, and the plan's list
    keeps missing the zero-test `-unit` targets.** `tddy-stdio`'s `stdio-echo-fixture`
    (`tests/fixtures/echo_child.rs`) builds as `bin-stdio-echo-fixture` with
    `bins = {"stdio-echo-fixture": "tests/fixtures/echo_child.rs"}`; the macro's support-module glob
    (`tests/*/**/*.rs`) only lists it as a source of each test, it is never compiled into one. The only
    test that starts it through `CARGO_BIN_EXE_*` is excluded. Three of this node's six lib crates
    (`connectrpc`, `stdio`, `tauri-rpc`) have no in-crate tests, so the plan's list left out their
    `-unit` targets, as it did for `tddy-session-actions` (lesson 27): after the first green run, diff
    `bazel query 'kind(rust_test, //packages/<crate>:all)'` against the list's `test` lines for every
    crate of the node, and add what is missing. The six `BUILD.bazel` files passed on the first run, with
    no annotation: transports and ports crates whose only third-party deps are tokio/axum/hyper need
    nothing. (#1300)
29. **A crate whose in-crate tests import a crate that is not on Bazel cannot have a `-unit` target.**
    `tddy-workflow-engine`'s `src/workflow/mod.rs` has `#[cfg(test)]` modules using
    `tddy_testing_commons`, so the whole `-unit` binary fails to compile (an integration test can be
    `excluded`; the in-crate tests cannot be split by file). The macro gets `unit_tests = False`
    (default `True`, so earlier callers are unchanged; its own commit), which declares no `<name>-unit`;
    the crate's TODO names it as "src (unit tests)". Check before planning: `grep -rl
    'tddy_testing_commons\|tddy_service' packages/<crate>/src`. (#1301)
30. **crate_universe unifies features over the whole workspace; `cargo test -p` does not, and a test can
    depend on that without saying so.** `tddy-coding-agent-specs`' `slots::cursor` test compares rendered
    JSON with sorted keys; under Bazel `serde_json` has `preserve_order` on (`tauri-build` →
    `schemars/preserve_order`, and `tree-sitter`'s build dependencies), so keys come out in insertion order
    and the test fails, while `cargo tree -p tddy-coding-agent-specs -e features -i serde_json` shows it off
    and cargo passes. A failing assertion that prints the same data in a different order is this. It is
    skipped by full name with `unit_test_skips` and the TODO says how to close it (compare parsed values);
    a `crate.annotation` can only add features, not remove one. `cargo tree --offline --workspace -e
    features -i <crate>` shows what the Bazel resolution sees. Closed for this test in #1309: the assertion parses both
    sides with `serde_json::from_slice::<Value>` and compares the values, which are equal in either key order, so the skip
    is gone; prefer that to a skip whenever the data, not its rendering, is what the test is about. (#1301, #1309)
31. **A test that writes an executable into its temp dir and runs it times out under the darwin sandbox,
    and the first-pass screen for "spawns a child process" misses it.** `tddy-agent-backend`'s
    `conversation_id_adapter_unit` writes a `#!/bin/sh` stub `agent` and mints a chat through it: two of its
    five tests fail with a 5 s `TimedOut` (not "No such file"), and the target passes with
    `bazel test --spawn_strategy=local`, which is the quick way to tell a sandbox cause from a build cause.
    The file is `excluded`; granularity is the file, so its three passing tests go too. Screen for it with
    `grep -ln 'PermissionsExt\|set_permissions' packages/<crate>/tests`. (#1301)
32. **`include_str!(concat!(env!("CARGO_MANIFEST_DIR"), …))` in a *test* is the answer lesson 4 left open:
    write the path relative to the file.** The macro's test-only `CARGO_MANIFEST_DIR` is a runfiles-relative
    package path (`packages/tddy-tui`), and `include_str!` resolves a relative path against the source
    file's directory, so rustc looked for `packages/tddy-tui/tests/packages/tddy-tui/src/view_state.rs`.
    `include_str!("../src/view_state.rs")` is the same file for cargo and for Bazel (the package files are
    already `compile_data`), a one-line Rust change cargo and nix do not notice; it is the "path lookup Bazel
    really needs". Find them with `grep -rn 'include_str\|include_bytes' packages/<crate>/{src,tests}`. (#1302)
33. **An architecture test that reads sibling crates' `Cargo.toml` and `src` needs them in the runfiles, and
    that is more than one node can add.** `tddy-core`'s three `*_shape` tests walk about a dozen siblings
    through `CARGO_MANIFEST_DIR/..` and failed with "has no manifest — the crate does not exist yet"
    (`tddy-presenter`'s `presenter_split_shape` reads only its own package and passed). Lesson 16's
    `test_data` filegroup would need an export in each sibling's `BUILD.bazel`, which belongs to other
    nodes, so the three files are `excluded` with a TODO. Screen with `grep -rn '\.parent()' packages/<crate>/tests`
    and read what the path joins to. (#1302)
34. **Do not take a planned "needs git / a child process" exclusion on trust — try the test first.** The plan
    excluded `tddy-sandbox-recipes`'s `lower_network_unit` as "runs git" (the word was `github` in a host
    name) and `tddy-tui`'s `virtual_tui_ctrl_c_kills_child` as "spawns a child process"; both pass under
    the darwin sandbox in about a second. Planning screens by grep, so a false positive costs a TODO file
    that has to be deleted again: take every planned `excluded` line out, run the list once, and put back
    only the files that fail. (#1302)
35. **A crate that is off Bazel because of two of its modules is split by what each module imports, and the
    module names and doc comments mislead.** `tddy-testing-commons` depended on `tddy-service`,
    `tddy-sandbox-runner` and `tddy-sandbox-darwin`. Only `sandbox_session_channel` used the runner and the
    darwin crate; `sandbox_fixtures`, which a grep for `tddy_sandbox_runner` also hit (in a doc comment), uses `std`,
    `libc` and `serde_json` and is imported by ten light crates; `tddy-service` was not used at all. Moving both
    modules into one crate would have given those ten crates the runner's graph, so they became two crates:
    `tddy-sandbox-fixtures` (light, on Bazel) and `tddy-sandbox-testkit` (runner, darwin; comes with the
    codegen cause). Read the `use` lines, not the doc comments: `grep -n '^use\|^pub use' src/<module>.rs`. (#1304)
36. **`restructure`'s `move_module_to_crate` creates the crate and moves the files, and the rest is by hand.** The
    deep check took about 20 minutes on a cold index and passed; the apply left a truncated manifest (a
    multi-line dependency copied one line), a re-export shim and the origin's now-unused dependencies, and did
    not re-point callers in other crates. The TODO `2026-12-22-restructure-move-module-to-crate-leaves-the-origin-wired.md`
    lists each. Budget the repoint: a script over `git grep -l <origin crate>` plus a `cargo check --all-targets`
    of each caller crate finds the rest. (#1304)
37. **A test that runs `cargo` gets the toolchain's own, as test data.** `tddy-testing-commons`' nine
    `dependency_graph` tests run `cargo metadata --no-deps` on temp workspaces and read `CARGO`;
    `@rules_rust//rust/toolchain:current_cargo_files` is one file, the cargo binary. The macro's `test_run_env`
    (own commit; run-time `env`, not `rustc_env`) takes `{"CARGO": "../$(rlocationpath @rules_rust//rust/toolchain:current_cargo_files)"}`
    with the label in `test_data`. The path is relative to the runfiles main directory, and `dependency_graph`
    runs cargo with `current_dir(<tempdir>)`, so the relative `CARGO` no longer resolved (`NotFound`): the test
    support canonicalizes a relative `CARGO` first (one Rust change, cargo-neutral). A test that runs cargo over
    the *real* workspace (`WorkspaceGraph::load()`) also needs every member's manifests and target files in the
    runfiles: lesson 39. (#1304)
38. **"Uses excluded crate X" is a promise that lifts the moment X is on Bazel, so grep the lists for it.** Moving
    `tddy-testing-commons` re-enabled eleven targets in four crates by deleting five `excluded` lines and a
    `unit_tests = False`, adding `dev_deps`. `grep -rn 'excluded crate\|excluded dev-dependency' docs/dev/todo`
    finds the next set. The in-crate tests that `unit_tests = False` dropped (`tddy-workflow-engine`) came back
    and passed; the macro option stays for the next crate that needs it. (#1304)
39. **A test that reads sibling crates takes their cargo files as `test_data`, and the macro declares them.**
    `tddy_rust_crate` declares `<name>-cargo-files` for every crate (`Cargo.toml`, `build.rs`, `src/**`, `tests/**`,
    `benches/**`, `examples/**`, each glob `allow_empty`); the root `BUILD.bazel` holds two lists that together are the
    workspace `members`: `_ON_BAZEL` (each crate's own filegroup) and `_OFF_BAZEL` (a root glob over the crates with
    no `BUILD.bazel` yet, since a glob cannot cross into a package but does reach a directory that has none).
    `//:workspace-cargo-files` is both plus the root `Cargo.toml` and `Cargo.lock`: `cargo metadata --no-deps`
    over it, a scan of every crate's `src` (`one_ssh_spawn_site`) and the satellite tests all take it. A test that
    reads a handful of named crates lists their filegroups instead (`tddy-core`'s three shape tests). **Every
    crate-move node moves its crate from `_OFF_BAZEL` to `_ON_BAZEL` in the same PR.** `members` is not all
    `packages/<name>`: `packages/tddy-desktop/src-tauri` is a member, and listing it as `tddy-desktop` made cargo fail
    with "failed to load manifest for workspace member". Take the list from `Cargo.toml`, not `ls packages`. (#1306)
40. **`Command::spawn` says `NotFound` for a missing working directory, not only for a missing program, and a
    dependency's `CARGO_MANIFEST_DIR` is baked in at its own compile.** The satellite tests call
    `WorkspaceGraph::load()`, which runs cargo in `env!("CARGO_MANIFEST_DIR")` *of `tddy-testing-commons`*: rustc
    baked a sandbox path, gone at run time, so every test died with `run cargo metadata: NotFound` although
    `CARGO` was right (a stand-in `CARGO` script was never even run). The macro's test-only fix (lesson 4) does not
    reach a library compiled for other crates' tests; `tddy-testing-commons`' `rustc_env` sets its own
    `CARGO_MANIFEST_DIR` to the package path. Look for this whenever a library reads its own manifest directory at
    run time on behalf of its dependents. (#1306)
41. **A build script that links a workspace crate and splits itself over `#[path]` modules needs two macro options,
    and nothing else.** `tddy_rust_crate(build_script = True, build_deps = ["//packages/tddy-codegen"], protoc = True)` is
    `tddy-supervisor`'s whole script (prost plus the workspace service generator); `tddy-service`'s 29 `compile_protos` calls
    live in `build/*.rs` behind `#[path]` and its `build.rs` `include_str!`s a supplement file, so
    `build_script_srcs = glob(["build/*.rs"]) + ["exec_tool_tonic_adapter_supplement.rs"]` (they become the script's `srcs` and
    `compile_data`). Both options default empty, so no earlier crate changed. The script that patches its own `OUT_DIR` output
    worked unchanged. Check `PROTOC` with `bazel aquery 'mnemonic("CargoBuildScriptRun", //packages/<c>:<c>-build-script)'`:
    it is the `toolchains_protoc` binary, not a nix one. (#1307)
42. **The grep screen over-excludes: run it (lesson 34) and expect about a third to pass.** Of 17 tests planned out for "spawns a
    process / needs a sandbox", seven now run: five as they were (`supervisor_service_environment`, `supervisor_socket_handoff`,
    `supervisor_user_sockets`, `build_acceptance`, `build_tools_acceptance`), `supervisor_names_no_coding_agent` after a `test_data`
    line (the specs filegroup, and the root configs it reads, handed out by a root `exports_files`), and `example_pipeline` after
    lesson 43's fix. What really failed was a **compile** error, not a sandbox: nine supervisor tests do
    `env!("CARGO_BIN_EXE_tddy-supervisor")` and `env!("CARGO_TARGET_TMPDIR")`, which Bazel does not define (n4's job). A failing
    in-crate test is checked under cargo on the host before it is skipped: `half_closing_stdin…` fails under `./dev cargo test` too, so it
    is `unit_test_skips`, and the TODO says so. (#1307)
43. **Walking a tree of symlinks: `tddy-fs`'s `metadata` is `symlink_metadata`.** `tddy-build`'s manifest discovery matched
    `FsKind::File` and `Dir`, so every `BUILD.yaml` in the runfiles (a symlink to the source file) was skipped and the test saw
    `UnknownTarget("app:build")`, no error naming a file. This is lesson 1 again, in a different crate: `grep -n 'metadata(' src` for
    any walker, and for a `Symlink` entry ask `metadata_follow` whether it is a file (a symlinked *directory* stays unfollowed: it can
    loop). The fix is cargo-neutral and has its own cargo test (`tests/discovery_symlinks.rs`, a symlink in a tempdir). (#1307)
44. **"Spawns a child process" was almost never the cause, a cached PASS hides a flake, and `no-sandbox` is not the cure for a
    cold first exec.** Of the 15 tests excluded for spawning children, 14 passed as they were. The 15th
    (`conversation_id_adapter_unit`) writes a `#!/bin/sh` stub into its temp dir and runs it under a 5 s deadline; it passed one
    run and failed 15 of 60 when the runs were parallel inside the sandbox (0 of 120 outside), and an attempt to tag it `no-sandbox`
    only hid why. The cause is macOS: the first exec of a file just written costs seconds (the system scans it) against 20 ms
    warm, and host load makes it worse. The same race failed `headless_driver_acceptance` and `headless_renderer_port` 5 of 5 on
    plain `master` under a load average of 80, and it had been fixed three times over, each in one test's own copy of the writer.
    **Every test writes its stub through `tddy_sandbox_fixtures::executable_script::write_executable_script`** (a leaf crate,
    re-exported by `tddy-testing-commons`' `stub_scripts` and `remote_target::write_executable`): it writes through a child
    process (no write fd to inherit, so no `ETXTBSY` on Linux), gives a `#!/bin/sh` script a first-line guard
    (`if [ -n "$TDDY_FIXTURE_WARMUP" ]; then exit 0; fi`) and execs it once with that variable set, so the scan is paid there and
    none of the script's body runs. A crate that cannot depend on `tddy-testing-commons` (it depends on `tddy-core`, which depends
    on `tddy-agent-backend`) takes `tddy-sandbox-fixtures` as a `dev_deps` entry. Six agent-backend suites use it now; 20 and 30
    parallel sandboxed runs of them under load: 0 failures. So run every re-enabled spawn test with
    `--nocache_test_results --runs_per_test=20` or more inside the sandbox, and if it flakes look for a cold-exec race before
    reaching for a sandbox exception: **a flaky test is red.** `tddy-sandbox-cgroups`' three files are
    `#![cfg(target_os = "linux")]`: on macOS they compile to zero tests, so their re-enabling proves only that they
    compile; whether they need `no-sandbox` on Linux is open (add a per-test tag option then, with the failure it cures). (#1308)
45. **Routing 176 spawn sites through one function: classify by the enclosing function's return type, and keep each site's own
    error handling.** `git grep 'Command::new("git")' -- 'packages/*/src'` matches nothing (a pathspec directory does not glob into
    its files): use `'packages/*/src/*'`. Rewrite test-module sites with `.expect(...)`; where the site already ends in
    `.output().map_err(...)`, wrap the whole chain as `tddy_git_exec::git_command().map_err(io::Error::from).and_then(|mut git| git....output())`
    so the existing handling is untouched; where a function returns a plain value, the same wrapper lands in the failure branch it
    already has; builder-form sites (`let mut cmd = Command::new("git");`) and the two public `tddy-git` constructors get a
    `Result`. Files that are only a `#[cfg(test)] mod x;` target look like production to a scan of `#[cfg(test)]` in the file itself.
    A script that edits text will not see which `Command` is imported (tokio's or std's): `cargo check --all-targets` on the
    touched crates is the arbiter, then remove the imports it reports unused. BSD `sed` has no `NNd` after a pattern; use python. (#1318)
46. **A test that starts a workspace binary needs the binary as a runfile, and its path is relative to the runfiles root.** The macro
    option is `test_bins = {"<bin>": "<label>"}`: the label joins every test's `data`, and `CARGO_BIN_EXE_<bin>` is set in the tests'
    `rustc_env` to `$(rootpath <label>)` (`rustc_env` expands `$(rootpath)` for a label in `data`; the tests run from the runfiles
    root, so the path is valid there). Four things went wrong on the way: (a) **a library-plus-binary crate has two targets named
    alike**: `//packages/tddy-askpass` is the rlib, the binary is `:bin-tddy-askpass`; the test "ran" the rlib and the shell answered
    `syntax error near unexpected token newline` at `!<arch>`; (b) **`workspace_bin("x")` looks in a directory, not at a label**:
    `TDDY_WORKSPACE_BIN_DIR` is set to the label's package, which only holds when the target is named like the binary (a bin-only
    package), so the macro sets it for those and fails if two packages are named; (c) **`Command::current_dir` makes a relative program path
    relative to the child's directory**: 10 of the 21 targets spawned `fake_lsp` with a workspace as working directory and got
    `No such file or directory`, so `tddy_workspace_bins::absolute_program` (a new function in the dependency-free helper crate, with
    cargo tests; cargo's own path is absolute and passes through) wraps the path at the sites that do it, and `tddy-lsp` and
    `tddy-code-restructuring` take that crate as a dev-dependency (workspace-internal; `Cargo.lock` gains two lines); (d) **a test about
    cargo's layout fails on any other layout**: `workspace_bins_acceptance` asserted `dir/deps == the test's directory`, which is
    cargo's; Bazel puts a test executable straight into its output directory, so the assertion also accepts `dir == the test's
    directory` (the layout logic itself is pinned by the crate's unit tests). All 21 files passed 20 parallel sandboxed runs; none
    needed `no-sandbox`. (#1319)
47. **Thirteen crates in one PR: generate the `BUILD.bazel` files from `cargo metadata`, then let the build name what is missing.** A
    crate's `deps` are its normal workspace dependencies and its `dev_deps` the dev-only ones, one label each; the script that wrote them
    (`dependencies` of the package, `kind` `None` or `"dev"`, only names in the workspace) took minutes and put every dev-dependency
    in `dev_deps`, including one that is **not on Bazel**: `tddy-tui-testkit`'s test imports `tddy-workflow-recipes`, whose label does
    not exist, and `bazel build //packages/<crate>:all` (which builds the test binaries too) said `unresolved import`. That test is
    `excluded_tests` with its cause (the crate that moves `tddy-workflow-recipes` re-enables it, lesson 38), and the dev dependency is
    left out of `dev_deps` until then. Two more results of running the planned exclusions (lesson 34): of fifteen "spawns a child process /
    runs git" files, **thirteen passed as they were**, real `git` and all; one, `tddy-github`'s `git_plumbing_shape`, only reads the
    sources of `tddy-git` and `tddy-session-worktree` and needed `test_data = [<crate>-cargo-files, …]` for each (the same fix as lesson
    40's sibling sources; a test that names another crate's path in its source is the tell); and one, `tddy-work-queue`'s
    `bounded_queue_fetch`, hits the cold first exec of a script it writes (lesson 44): 17 of 20 sandboxed and 10 of 20 unsandboxed
    runs fail at a load near 60. Writing its stub through `write_executable_script` was not the whole cure (3 to 7 of 20 still failed): one of its
    three tests asserts on what the stub wrote, so it needs git to start the stub *inside the fetch bound* the other two tests set short, and on a
    starved host a spawn can stall for seconds (a plain `git push` took 5 s in the trace). The cure was to move that test into a binary of its own
    that sets no bound, so nothing in it is timed; widening the bound did not help. It is **not** tagged `no-sandbox`. A test that reads what a
    bounded child did must not run under the bound meant to kill it.
    Always count failures over `--runs_per_test=20`, with and without `--spawn_strategy=local`: only then is a flake a flake and not a
    sandbox cause. A crate with an `fs_port.rs` guard gets the negative control (lesson 13): plant `std::fs::read("x")` in
    `src/lib.rs`, expect `src/lib.rs:<line>` in the failure, restore. (#1310)
48. **Running every test against a stub git: the inventory finds what the stub lacks, and what bypassed the seam.** (a) **Put the test helper in a leaf crate.** `tddy-testing-commons` depends on core, sandbox,
    task, agent-backend; on Bazel those cannot take it as a dev-dependency (a cycle), so `git_stub::command()` lives in the dependency-free `tddy-workspace-bins` and testing-commons re-exports it. (b) **A grep for
    `Command::new("git")` is not the inventory.** Four spawns in `tddy-code-restructuring` went through `spawns.command("git")` and ran the host git on a stub-made repo ("inflate: data stream error"); search every
    spelling (`command("git")`, `"git"` passed to a wrapper) and read each failure's text. (c) **Run the crates, scoped, to find the marker set**: 25 crates, one at a time, with `--test-threads` low; a failure carrying
    `tddy-git-stub: unsupported: git <cmd>` is a capability to mark (`host_git_until`, one per test, TODO naming the node), a failure on a local command is a stub bug. What the inventory turned up: `git --version` (suites probe it),
    `GIT_INDEX_FILE` scratch indexes (five production crates), `-c core.hooksPath=/dev/null`, `--literal-pathspecs`, `GIT_EDITOR=true` exported everywhere. (d) **A production caller that swallows a git failure hides the gap**
    (`check-ignore` returned an empty list): such tests fail with no refusal text, so read the call, not the message. (e) **`host_git_until` mutates a process-wide variable**: one marked test at a time (a mutex), and an
    unmarked test running in parallel in the same process can see the host git while it lives; nextest and `./test` serialise. (f) **A crate that lends a guard across `.await` is fine for `#[tokio::test]`**, but not for a
    spawned task: the guard is `!Send`. (g) **Mass edits: rustfmt misplaces a trailing `// TODO` after a long `let`**, putting it on its own line above keeps `rustfmt` stable. (h) **A rebase can leave a Bazel macro edit working on a stale copy**: after master added `run_env` above my `TDDY_GIT_BIN` block, the assignment landed on a dict copied *after* `run_env` was built, so no Bazel test saw it — CI (no Bazel job) stayed green and only `scripts/bazel-acceptance.sh` caught it (3 of 8 failed with "stub is not built"). Re-run the Bazel list after every rebase that touches `bazel/*.bzl` or a BUILD file. (i) **A marker's process-wide switch is racy under Bazel**: a `rust_test` runs one process per binary, so `host_git_until` flipping `TDDY_GIT_BIN` let an unmarked test start the host git on a stub-made repo ("stream did not contain valid UTF-8" — the stub reading git's binary index); nextest hides it with a process per test. The macro passes `--test-threads=1` while `git_stub` is on (FIXME: dropped with the last marker). (j) **A new workspace member goes into `_ON_BAZEL`** in the root BUILD.bazel, or every test that runs `cargo metadata` in its runfiles fails with "failed to load manifest for workspace member"; and the three crates master moved onto Bazel while this PR was open (`tddy-projects`, `tddy-session-sync`, `tddy-work-queue`) each needed `tddy-workspace-bins` as a dev dep (session-sync also `tddy-git-exec` as a dep) — `--all` found them, the per-PR list did not. Final: `--all` 20 lists, 517 tests pass.
49. **Eleven daemon crates in one PR: a generated `BUILD.bazel` is a snapshot, and the excluded set is whatever the screen leaves.** (a) **Re-diff `Cargo.toml` dev-dependencies against the BUILD files
    after every rebase.** The node was generated from `cargo metadata`, then master merged #1320, which added `tddy-workspace-bins` as a dev-dependency of two of its crates; cargo needed nothing, Bazel failed at
    compile with "unresolved import `tddy_workspace_bins`". `git diff <old base> origin/master -- 'packages/*/Cargo.toml'` for the node's crates is the check. (b) **Screen the planned exclusions once, all at
    once (lesson 34), and expect most to pass**: 64 files were planned as excluded, 47 passed under Bazel as they were, so the list grew from 163 to 210 tests. The 17 that stay each have one named cause in
    their TODO: a crate not on Bazel (livekit, session-lifecycle), `include_str!` of a *sibling* crate's source at compile time, `rg` / `tmux` / a real `ssh` alias (host tools), web-package fixtures with no
    BUILD, and the stub git lacking `upload-pack`. (c) **A compile-time read of a sibling crate's source is not the test-time read of lesson 33.** `test_data` reaches the runfiles, not rustc's inputs, and a
    relative `include_str!("../../tddy-x/src/y.rs")` leaves the package: it needs a `test_compile_data` macro option, which does not exist yet (named in the TODO of each file it blocks). (d) **A
    `cargo metadata` test needs `CARGO` too (lesson 37)**, not only the `-cargo-files`: `test_run_env = {"CARGO": "../$(rlocationpath @rules_rust//rust/toolchain:current_cargo_files)"}`. Root
    configs a test copies (`dev.daemon.yaml`) need `exports_files` at the root. (e) **The node that moves a crate re-enables what waited for it (lesson 38), by grep**: `grep -rn 'tddy-terminal-rpc'
    docs/dev/todo/*bazel*` found `tddy-service`'s `unbundle_service_split`, which reads that crate's `.proto`; a `filegroup(name = "proto")` in the moved crate, as `tddy-coding-agent-specs` has for `specs`,
    puts it in the reader's `test_data`, and the `excluded` line moves from the old list to this node's. (f) **Three parallel `--runs_per_test=3` over four crates at load 120-245 failed one test 3 of 3**
    (`tddy-host-service-unit`, a fake `gh` script "did not answer within 5s"; macOS first-exec slowness, lesson 44) and it passed alone: the failure is load, but "flaky is red" still needs the
    `--runs_per_test=20` count at normal load before the node is called done. (#1311)
50. **A build script that rewrites committed files is split into a generator function and a test that compares, and a library that reads `CARGO_MANIFEST_DIR` at compile *and* run time needs both
    answers at once.** (a) `tddy-workflow-recipes`'s `build.rs` validates `generated/` and rewrites `schema-manifest.json` and two `.rs` files next to the sources; a Bazel action cannot write there. The
    generator became `pub fn generate_into(manifest_dir, out_dir)` in `build/generate.rs`; `build.rs` is its caller over `generated/` (`#[path = "build/generate.rs"] mod generate;`, so cargo behaves as
    before and `cargo build` still regenerates), and `tests/generated_files_are_current.rs` includes the same file by `#[path = "../build/generate.rs"]`, generates into a `tempfile` directory and
    compares byte for byte. The macro gets no `build_script`; the test is the Bazel check, and it runs under cargo too. (b) **Negative control** as for any guard: append a line to a committed generated
    file, expect the test to name `generated/<file> is out of date`, `git checkout` it. (c) **The library compiled fine and its own `-unit` target did not**: the macro gives test targets a
    runfiles-relative `CARGO_MANIFEST_DIR`, and `include!(concat!(env!("CARGO_MANIFEST_DIR"), "/generated/x.rs"))` then resolved against the source file's directory (`src/packages/.../generated/x.rs`).
    Lesson 32's answer, `include!("../generated/x.rs")`, is the same file for cargo and Bazel and settles lesson 4's open question for non-test targets too. `include_dir!("$CARGO_MANIFEST_DIR/generated")`
    needs no edit: it expands the variable and reads relative to rustc's working directory, the execroot, where the package path is right. (d) **The same library's run-time reads** (`proto_root()` and
    `generated_manifest_path()` build a path from `env!("CARGO_MANIFEST_DIR")`) are baked in at the *library's* compile, an absolute sandbox path that is gone when a test runs: `rustc_env =
    {"CARGO_MANIFEST_DIR": "packages/<crate>"}` on the crate (lesson 40), which every target, tests included, then shares. (e) **All six planned exclusions passed**: the five `bugfix`/`merge_pr`/`pr_stack` ones
    run git, and they pass on the stub git from #1320 (some under a `host_git_until` marker); the planned exclusion list was a grep screen of the old world, lesson 34's rule held again, and the crate has no TODO of its own. (f) **A crate that
    waited for this one comes back in this node's list**: `tddy-service`'s unit tests (`unit_tests = False` removed, `tddy-workflow-recipes` a `dev_deps` entry) and `tddy-tui-testkit`'s `virtual_tui`
    (`excluded_tests` removed), their old `excluded` lines deleted from the earlier lists and their TODO files with them (lesson 38). (#1312)
51. **A test that applies its own macOS seatbelt profile cannot run inside Bazel's darwin-sandbox, and `bazel run <test target>` is the quick way to tell a sandbox cause from a test cause.** (a) `sandbox-exec: sandbox_apply:
    Operation not permitted` (exit 71 from the confined child) is macOS refusing a second profile on a process that already has one: `tddy-sandbox-darwin`'s `profile_loopback_validity` and `seatbelt_confinement_acceptance` fail on
    that, every test, not a flake. Screen for it with `grep -ln 'sandbox-exec\|sandbox_apply\|seatbelt' packages/<crate>/tests`; the file stays `excluded`, the TODO says what it needs (a test tag that turns the sandbox off for exactly
    those targets, which leaves hermetic execution and is a decision to record in the PR's `## Decisions`, or a runner where nesting is allowed). It is not the same cause as a test that merely *starts* the runner: `sandbox_runner_acceptance` and `secret_channel`
    pass with the runner binary as `test_bins` (cross-package label, `//packages/tddy-sandbox-runner:bin-tddy-sandbox-runner`). (b) **A failing test with no text in `test.log`**: libtest printed `FAILED` and nothing else, so lesson 31's
    `--spawn_strategy=local` was the wrong first move (and is a diagnostic only, never the cure). `bazel run //pkg:test-name -- --nocapture <filter>` runs the same binary with the same runfiles outside the test sandbox: it failed the same way,
    so the sandbox was cleared in one command. An absolute path for `CARGO_BIN_EXE_*` and `TERM` were tried and did not help; the cause stays unknown and the TODO says so and what to run next, rather than a guessed reason.
    (c) **A dev-dependency cycle cargo allows** (`tddy-sandbox-darwin` dev-depends on `tddy-sandbox-testkit`, which depends on it) builds on Bazel because the test targets are separate from the library. (d) **Lesson 34 again, in numbers**: 13 files were planned
    out across four crates; 9 passed as they were (`model_registry_store_unit`, `runner_cli_surface`, all five of `tddy-screen-sharing`, `sandbox_runner_acceptance`, `secret_channel`), and one of the 5 screen-sharing ones needed only
    `test_data = ["//:workspace-cargo-files"]` for the sibling read. (#1313)
52. **A test that starts a host tool (`qemu-img`, `qemu-system-aarch64`) fails in the sandbox with "No such file or directory", and a screen by grep finds only some of them.** (a) Bazel's test sandbox runs with a clean `PATH`: `/opt/homebrew/bin` is not on it. The signature is `qemu-img must be on PATH`, `failed to spawn qemu-img info`, or `qemu-system-aarch64 is not on $PATH`, 12 test files over `tddy-build-qemu`, `tddy-vm` and `tddy-vm-build` in this node. Screen for it with `grep -ln 'Command::new("qemu\|qemu-img\|qemu-system' packages/<crate>/tests packages/<crate>/src`, but only the run decides: the planned list (a grep screen of the old world) had 25 files, and the real set was different in both directions (two the plan expected to pass fail, fifteen it expected to fail pass). (b) **The one-line way in, measured**: `bazel test --test_env=PATH=/opt/homebrew/bin:/usr/bin:/bin` made all four sampled targets pass (0.4 to 0.8 s each). It puts the host's qemu inside the test, so the result depends on what is installed, and the macro has no `test_env` pass-through for a host tool; the files stay `excluded`, and the TODO names that option next to the hermetic one (a qemu fetched or built by a Bazel rule, handed over as `data`). It is the operator's call, not taken here. (c) **A test that reads a file at the repository root** (`tddy-vm-testkit`'s `deploys_every_binary_the_install_script_requires` reads `./install` two levels above the package) needs that file exported (`exports_files` in the root `BUILD.bazel`, `//:install`) and listed in `test_data`; the test finds it through the runfiles-relative `CARGO_MANIFEST_DIR`. (d) **Lesson 34's numbers**: of 25 planned exclusions 15 passed as they were (`tddy-vm` 11 of 20, `tddy-vm-build` 2 of 3, `tddy-vm-testkit` 2 of 2; `tddy-vm-testkit`'s TODO is deleted), and `tddy-build-qemu`'s `example_qemu_image` and `tddy-vm`'s `vm_service_acceptance`, which the plan expected to pass, are excluded for the host tool. (e) **`tddy-screen-sharing`'s lesson (#1313) held**: a hang guard written for an idle machine is not an assertion about speed; none was tripped here. (#1314)
53. **A package with no library and no binary is a tests-only crate, and the macro now takes it; four more things a test reads at run time that Bazel does not give it by default.** (a) `tddy-integration-tests` has only `tests/`: `lib = False` with no `bins` (the macro allowed neither before, and its `src/**` glob must be allowed empty); every `tests/*.rs` then gets the package's normal and dev dependencies together. When `tests/common/mod.rs` names a crate that is off Bazel (`tddy_coder`), every test that has `mod common;` fails to compile, not only the one that calls it: 39 of 45 files here, all excluded with one cause and coming back with `tddy-coder` (lesson 38). (b) **A test that includes a sibling crate's source at compile time** (`include_str!("../../tddy-workflow-recipes/src/…")`, already relative) fails with "couldn't read" because the file is not an input of the sandboxed compile: `test_compile_data = ["//packages/<sibling>:<sibling>-cargo-files"]` hands it over (that filegroup globs `src/**`); a sibling that is not on Bazel has no filegroup, so the file stays `excluded`. (c) **`CARGO_BIN_EXE_<bin>` read with `std::env::var_os` at run time** is not in the environment, because the macro set it only for `rustc`; `test_bins` now sets it for the run too. (d) **`env!("CARGO")` is not defined by Bazel**: read `CARGO` at run time (cargo sets it for a test, and `test_run_env` + the toolchain's `current_cargo_files` set it here) and make it absolute with `tddy_workspace_bins::absolute_program` when the child runs in another directory. (e) **A test that compares serde_json output as a string can differ between cargo `-p` and Bazel**: crate_universe resolves features across the whole workspace, where tauri's build dependencies turn on `preserve_order`, so keys come out in insertion order; one `tddy-session-activity` unit test is skipped for it and its TODO says to compare `Value`s. (f) Bazel overrides `TMPDIR` with its own `TEST_TMPDIR` (setting it in `test_run_env` did nothing, and `--test_tmpdir=/tmp/x` still left the path above macOS's 104-byte unix socket limit); a test that binds a socket under `temp_dir()` fails with `path must be shorter than SUN_LEN`, in the sandbox and through `bazel run`. (g) **Lesson 34's numbers**: of 63 planned exclusions 14 passed as they were, 49 stay out; `bazel run` of a failing target separated the sandbox cause (`hermetic_build_action_acceptance` passes outside it, 4 of 4) from the test cause (lesson 51). (g2) **Stress finds what one run hides, and a test that writes a fixed name in `std::env::temp_dir()` collides with its own parallel copies** (`--runs_per_test` runs them at once; Bazel leaves `TMPDIR` at the host's `/var/folders/…` on macOS, so the directory is shared with every other test): `output_parsing` failed 1 of 5 and `workflow_runner_debug_log` 7 of 10 in parallel. Running them serially only hides it: the fix is a `tempfile::tempdir()` per test (six files in `tddy-integration-tests` had the pattern, four ran), then `--runs_per_test=20 --local_test_jobs=8` over the whole crate; grep the included tests for `temp_dir().join("` first. Three tests that passed the list but call `Command::new("git")` through a helper use the host's git, never the stub (the grep for `Command::new("git")` finds only direct calls): excluded after failing 1 to 3 of 5 runs. (h) **A moved crate's rows leave the cause TODOs' tables** (`bazel-vm-crates`, `bazel-protobuf-codegen-build-scripts`, ...): #1314 missed it and this node removed the rows of both. (#1315)
54. **Moving a crate re-enables what waited for it: grep the TODOs the moment it moves, and treat every fixed temp-directory name as a parallel-run bug.** (a) `tddy-coder` and `tddy-agent-launch` moved here, and the TODOs that named them came back: 39 `tddy-integration-tests` files (`dev_deps` and `test_bins = {"tddy-acp-stub": "//packages/tddy-acp-stub"}`; 35 of them pass), `tddy-spawn`'s unit tests and both of its excluded files (`test_compile_data` from `#bazel-rust-2` 17/19 hands over `tddy-coder`'s and `tddy-daemon-kernel`'s sources), so its TODO is deleted. Run `grep -lE 'tddy-(<moved crates>)\b' docs/dev/todo/*bazel*` right after the BUILD files, and take the exclusions out before screening, not after (lesson 34, lesson 38). (b) **A `concat!(env!("CARGO_MANIFEST_DIR"), "/src/run.rs")` that includes the package's own source** fails the same way as a sibling's: write `include_str!("../src/run.rs")`, relative to the test file (lesson 32); three files here, no behaviour change. (c) **`tmux`, `sshd`, `ssh-keygen` are host tools** like `qemu-img` (lesson 52): five `tddy-cli-sessions` files and eight `tddy-agent-launch` ones stay out, the host-`PATH` question belongs to the operator. (d) **`test_bins` finds binaries of one package only**: a test that needs `tddy-askpass`, `tddy-tools` and the runner (`TDDY_WORKSPACE_BIN_DIR` is a single directory) cannot be given them yet; the TODOs say a directory holding all of them (a `genrule` or `pkg_files`) is the way. A bin-only package's own target needs no `bin-` label (`//packages/tddy-acp-stub`). (e) **The temp-directory collision of lesson 53 was wide**: 218 `std::env::temp_dir().join("tddy-…")` fixed names in 24 files of `tddy-integration-tests`; the re-enabled tests failed 1 to 3 of 5 runs at 8 parallel jobs. The fix is the name plus `std::process::id()` (a mechanical regex, then `rustfmt`), no behaviour change; a helper's `format!("…-{}", label)` needs it too (`demo_integration` still failed 3 of 20 until its last one was fixed). The gate is `--runs_per_test=20 --local_test_jobs=8` over the whole crate (55 targets, 0 failures), not a serial run. (f) **A failure that persists through `bazel run`** (`host_launch_tools_shim_acceptance`, `host_launch_delivery_acceptance`: the `send` answer is not one JSON line) is not the sandbox; both stayed out with the next step written; the cause was found afterwards, and both run (lesson 56 (b)). (g) **Lesson 34's numbers**: of 50 planned exclusions 35 passed as they were, 15 stay out. (#1316)
55. **A third-party build script that spawns a host tool gets the tool from a Bazel toolchain, on `PATH`; and a library's `env!("CARGO_MANIFEST_DIR")` is a dead sandbox path at run time.** (a) `wasmtime-c-api-impl`'s `build.rs` runs a bare `Command::new("cmake")` with `-P` (script mode), so it ignores `CMAKE` and needs no make or ninja: the plan's `build_script_env = {"CMAKE": …}` would not have been read (read the script before choosing the env var). Prove the need first (without the annotation: ``failed to spawn `cmake` ``), then `bazel_dep(name = "rules_foreign_cc", version = "0.17.0")` (released 2026-10-25) and `tools.cmake(mode = "binary", version = "3.31.12")`: its default is a prebuilt Kitware cmake per execution platform, which is what makes it hermetic (the host has `/opt/homebrew/bin/cmake`, and the build still cannot see it). (b) The toolchain exposes cmake as a toolchain, not a file whose directory a `PATH` can name: `bazel/cmake.bzl` (`//bazel:cmake`) reads the `cmake_toolchain`'s files, finds the one `bin/cmake`, and gives its directory as a `TemplateVariableInfo` variable `CMAKE_DIR`; the annotation is `build_script_data` + `build_script_toolchains` = `//bazel:cmake` and `build_script_env = {"PATH": "$${pwd}/$(CMAKE_DIR)"}` (`$${pwd}` is the action's execroot, made absolute by the runner; the cmake `share/` modules sit beside `bin/`, so the staged tree must come along). **In a `crate.annotation` a label of this repo is `@@//bazel:cmake`**: a bare `//bazel:cmake` resolves inside the generated crate repository (`no such package '@@rules_rust++crate+crates__…//bazel'`). Prove it with `bazel aquery` on the script's `CargoBuildScriptRun`: `PATH=${pwd}/external/rules_foreign_cc++tools+cmake-3.31.12-…/bin` and the cmake binary among the inputs. (c) **A library's `env!("CARGO_MANIFEST_DIR")` is the compile sandbox's absolute path** and is gone at run time: `tddy-zed-extensions`' `testkit` (src, behind the `testkit` feature) reads `tests/fixtures` with it from other crates' tests. `rustc_env = {"CARGO_MANIFEST_DIR": "packages/<crate>"}` (as `tddy-testing-commons`, lesson 51) makes it the runfiles-relative path, and the reading crate's tests need `test_data = ["//packages/<crate>:<crate>-cargo-files"]` (here for `tddy-index-daemon`). (d) **A relative `CARGO_BIN_EXE_*` breaks a test that starts the binary in another directory** (a language server in a fixture workspace: `packages/tddy-lsp/bin-fake_lsp: No such file`): wrap it in `tddy_workspace_bins::absolute_program(env!(…))` — 20 sites in 13 files, mechanical, the precedent is `tddy-lsp`'s own tests; a crate without that dev-dependency (`tddy-lsp-executor`; no `Cargo.toml` change allowed) gets a six-line local helper. (e) **A helper's return type may have to change** (`the_fake_server() -> &'static str` became `String`). (f) **Lesson 34's numbers**: of 27 planned exclusions 23 passed as they were (the screen takes every exclusion out first; those that failed only for want of `test_bins`, the absolute path or a fixture `test_data` came back with them); 4 stay out: two `tddy-index-daemon` plan-apply files that fail inside and outside the sandbox and (as measured then) with `cargo` on `PATH` — a measurement lesson 56 (a) corrects: the cause is a missing `cargo` on the test's `PATH`, the seatbelt test of `tddy-sandbox-app` (two binaries from two packages, and a nested seatbelt), and `tddy-zed-extensions`' `language_server_acceptance` (see (h)). (g) **Re-read the cause TODOs when the last root closes**: with `tddy-index-daemon` and the VM libraries on Bazel, two cause records had no cause left and were deleted, and what remains is 20 crates behind `tddy-livekit` (the plan expected the protobuf record to close and the VM one to stay): `2026-12-22-bazel-rust-3-native-sdks.md` orders them. (h) **The stress run found a crash, not a collision, in one file**: `language_server_acceptance` aborted (SIGABRT) 1 run in 20 under host load, twice in the node's own stress and once more at 20 runs (never in 160 runs of the target alone). Read the macOS crash report (`~/Library/Logs/DiagnosticReports/<test>-*.ips`: `exit_code Aborted` in `test.log` carries no message): the aborting thread is wasmtime's Mach-port trap handler (`machports::handler_thread`). Not a test race; possibly a real macOS risk for the daemon. It is excluded with its TODO naming the reproduction and two things to try; `./test` runs cargo with `--test-threads=1`, which hides it. Root cause and fix: lesson 56 (c)-(d). (i) **The stress run also found five fixed temp-directory names** in `tddy-tools`' unit tests (`#[serial]` serialises within one process only): `std::process::id()` in the name, as in lesson 54. (#1317)
56. **A failure that survives `bazel run` has an environment cause: bisect the environment on the runfiles binary, and make the failure speak before guessing.** (a) Run the test binary directly from its `.runfiles/_main` with `env -i` and add variables one at a time (`PATH`, `HOME`, `TDDY_GIT_BIN`, `CARGO_BIN_EXE_*` as the macro sets them): the three `tddy-index-daemon` plan-apply tests failed with a bare `PATH=/usr/bin:/bin` and passed with `PATH=$HOME/.cargo/bin:…` and `HOME`, because the apply's compile gate spawns `cargo` by name (`runner/compile_gate.rs`). Lesson 55 (f)'s "still fails with `cargo` on `PATH`" was wrong: `$S/bz.sh` runs Bazel under a clean environment, so `--test_env=PATH` inherited a bare `PATH`. **Pass the value, `--test_env=PATH=<dirs>`, never the bare name**, and confirm through Bazel after the direct run. The files stay out with the proven cause (a host tool, the operator's call) and the open-layer way forward written (a hermetic `cargo` from `@rules_rust//cargo:current_cargo_toolchain` with its sysroot, as `bazel/cmake.bzl` does for cmake). (b) **GNU-only flags in a shell script a test runs**: the `tddy-tools` shim for a target computed its timestamp with `date +%s%3N`; macOS `date` prints `%3N` literally, so `send` answered invalid JSON (`expected ',' or '}'`, column 111) — nix's coreutils on `PATH` hid it from cargo, Bazel's `PATH` (`/usr/bin:/bin`) did not. A guard test puts a POSIX-only `date` stub first on `PATH` (it fails under nix too, which is the point) and the shim uses `date +%s` times 1000: **whole-second resolution of `sent_at_unix_ms`, a production change**; no receiver orders or dedups by it (the daemon stamps receipt in ms; messages are matched by `message_id`), checked by grepping every `sent_at` reader before choosing. Both `send` tests (`tddy-host-roster`, `tddy-agent-launch`) run on Bazel once that fix is under them. **A product defect a migration finds goes to its own PR off master** (#1337), so it lands without waiting for the stack; the node keeps the re-enables and the lesson. (c) **A thread a test spawns inherits libtest's output capture**, so a library thread's `eprintln!` before an `abort()` is lost with the process: pass `--test_arg=--nocapture` to read it, and keep the macOS crash report (`~/Library/Logs/DiagnosticReports/*.ips`) beside it. That is the feedback loop for a crash that leaves only `Aborted` in `test.log`. (d) **wasmtime 36's macOS Mach-port exception thread aborts the whole process when a signal interrupts its `mach_msg`** (`mach_msg failed with 268451845 (10004005)`, `MACH_RCV_INTERRUPTED`, because the receive is made with `MACH_RCV_INTERRUPT`): process-directed signals with a handler (a reaped child's SIGCHLD) go to the main thread unless it is inside that handler, and then to the next thread, which is that one (thread 1 in both crash reports, `language_server_acceptance` 1 run in 20 under load). Not a test race: a risk for the daemon and Tddy Desktop. Reproduced on demand by an engine, a slow SIGUSR1 handler, the test thread blocking SIGUSR1 and 3000 `kill(getpid(), SIGUSR1)` (abort in 1.4 s); fixed by `Config::macos_use_mach_ports(false)` in one `wasm_config::engine_config()` shared by the grammar loader and the extension host (wasmtime asserts every engine of a process agrees), **a production wasmtime configuration change**; what macOS loses is Mach-port forwarding of non-guest faults to foreign crash handlers (breakpad), which neither the daemon nor Desktop installs. The regression test goes through `GrammarStore::new` (red: abort; green: pass), and the crate's 9 targets ran 20 times at 8 jobs without a failure. Both fixes and their tests are #1337. (e) **Lesson 34's numbers**: of the 5 undiagnosed exclusions of the crate stack 3 were fixed and re-enabled (the aborting file and the two `send` files, by #1337) and 2 got their proven cause. (#1336)
57. **A tool a test's code spawns by name needs an absolute directory on `PATH`, and a toolchain is several directories, not one.** (a) The restructure engine's compile gate and tidy run `cargo check` and `rustfmt` by name with `current_dir` on a temporary workspace, so a runfiles-relative `PATH` entry (what `$(rootpath)` gives) no longer resolves there, and Lesson 37's `CARGO=../$(rlocationpath …)` — enough for a test that passes `CARGO` to `Command::new` itself — is not enough. `tddy_rust_crate(test_toolchain = True)` puts the toolchain's `cargo`, `rustc`, `rustc_lib`, std and `rustfmt` into `test_data` and names three of them by **runfiles path** (`TDDY_TOOLCHAIN_CARGO`, `_RUSTC`, `_RUSTFMT`); the test calls `tddy_workspace_bins::toolchain::toolchain_on_path()` once, which resolves them against `TEST_SRCDIR` (**not** the working directory: the tests run with `_main` as cwd and a `../` form only works while it stays there; the first try used it and failed on a sandboxed path that was not where the files were), prepends their directories, sets `RUSTC`, and gives cargo a `CARGO_HOME` under `TEST_TMPDIR`. A no-op under cargo, where the variables are unset. (b) **Look in the runfiles before assuming the layout**: `cargo` is in `<tools>/bin`, but `rustc` and the sysroot it finds relative to itself are in `<tools>/rust_toolchain/bin` and `…/lib`, and `rustfmt` comes from a separate nightly repository whose `bin` also holds a nightly `rustc`; the error `could not execute process \`rustc -vV\` (never executed)` was `cargo` found and `rustc` not. `rustfmt` has no one-file target, so the macro passes every file of it with `$(rlocationpaths …)` and the helper picks the one named `rustfmt`. (c) A `Once` that panics poisons every later test of the binary with a misleading message: the helper's panics carry what is missing and the first failure is the one to read. (d) **A test file that was never run before brings its own flakes: stress it before trusting it.** `--all` failed once on `warming_a_root_forwards_the_servers_phases…` in the newly enabled `code_index_service_acceptance`, and 5 of 40 solo runs failed with no load at all, so it was not Bazel: the fake server sends its last `report`, the phase's `end` and its quiescence within microseconds, and whether the warm's follower wakes between them (an extra message at 75%) or after all three (the ready message alone carries it) is a race. Printing the stream's shape over 40 runs showed the three shapes; the test now asserts the phases in order with repeats collapsed (`dedup`), 100 of 100 and 20 at 8 jobs pass. The assertion was wrong, not the daemon: every message is true. (e) No new dependency: rules_rust already provides all five targets. `tddy-code-restructuring`'s own suites (#1324) can use the same option; this node does not touch that crate. (#1338)
58. **The stub never serves packs, and the seam must reach every git spawn.** (a) **A fixture `git` shim that `host_git_until` can find loops on itself**: the guard points `TDDY_GIT_BIN` at the first `git` on `PATH` — the shim — so the shim detects that case (`-ef` self-test) and delegates past its own directory to host git. (b) **Pack verbs get an explicit marker, never a silent fallback**: the stub copies objects but does not speak the pack protocol, so the fixture shim refuses pack verbs loudly and each test that needs serving carries `host_git_until("git-stub-merge")`, which #1325 resolves. (c) **A scrubbed child env drops the seam**: a daemon-side spawn with an explicit env loses `TDDY_GIT_BIN` and the shim refuses; resolve the program through `tddy-git-exec` and propagate the variable (unset in production, nothing added). (d) **A removed container releases its host ports asynchronously** (testcontainers reaps on drop): the next starter's `:0` pick can collide on Docker's bind, so the testkit skips recently handed-out ports recorded in a host-shared file and probes on 0.0.0.0, where a port held on any interface is genuinely taken. (e) **`remote set-url/get-url --push` stores a pushurl the push transfer prefers**, and `get-url`/`remote -v` rewrite through `url.insteadOf` like git — the query-branch and orchestrator suites needed pushurl resolution; recorded from real git. (f) **A refusal reads no stdin**: dispatch refuses unknown verbs/flags before any stdin read (`commit-tree` without `-m` excepted, like git), locked by a regression test with a panicking stdin source — a never-EOF pipe can never hang the stub. (#1321)
59. **The diff node pays for three formats git invented for other tools.** (a) **The index is a format, not a sidecar**: cargo reads a stub-made repo through libgit2, which rejects any `index` that is not git's binary v2 with a trailing SHA-1 ("Shared index checksum mismatch"). Writing v2 (and reading both v2/v3 and the legacy stub text format, so an older fixture still opens) unblocked every `git-stub-diff` marker in `tddy-code-restructuring`; the object store stays stub-private, because the readers of a stub repo (cargo, libgit2) ask for the index and the file bytes, never the objects. (b) **`packed-refs` is the same lesson for refs**: `pack-refs --all` plus packed reads (loose wins) let the stub read a repository real git packed — and real git read the stub's `packed-refs` back when checking interop. (c) **A binary patch obsesses over details a text patch ignores**: full (unabbreviated) hashes on the `index` line, five base85 characters for even a short final group (padded with zero bytes), a literal for each direction. Getting the group padding wrong decodes fine in your own round trip and still reads as `corrupt binary patch` in real git — cross-apply the generated patch with the installed git, and apply a git-generated delta with the stub, before calling it done. (#1323)
60. **Re-enabling `tddy-code-restructuring` and `tddy-git-clone`: separate live `rust-analyzer` by running every file, wire `test_toolchain`, and account for Bazel's `bin-` binary name.** (a) **Running all 74 excluded `tddy-code-restructuring` files (lesson 34)** split them cleanly: 16 pass (8 as-is, 8 after wrapping `CARGO_BIN_EXE_fake_lsp` in `tddy_workspace_bins::absolute_program` + `test_toolchain = True` + `bin-tddy-git-stub`), and all 58 remaining files fail 58/58 exclusively with `ServerNotFound("rust-analyzer: No such file or directory (os error 2)")` — staying in `excluded_tests` with that proven cause and a narrowed TODO (no hermetic `rust-analyzer` in Bazel yet). (b) **All 21 previously skipped `runner::tidy` / `runner::tidy::format` unit tests pass** with `test_toolchain = True` (lesson 57, `#1338`) in `packages/tddy-code-restructuring/BUILD.bazel` and `tddy_workspace_bins::toolchain::toolchain_on_path()` called from the tidy, format and harness test fixtures. (c) **Bazel's `tddy_rust_crate` names a lib+bin package's binary `bin-<name>`, not `<name>`**: `tddy-git-stub` runs as `packages/tddy-git-stub/bin-tddy-git-stub`, so `spawn_record/redact.rs`'s `ALLOW_LIST` (which only named `"git"` and `"tddy-git-stub"`) withheld its argv as `<5 arguments, not recorded>` and `spawn_record_acceptance.rs`'s `is_git()` missed it — both now recognise `bin-tddy-git-stub` too, with a unit test in `redact.rs`. (d) **`tddy-git-clone:test-clone_helper`** was still hunting for host `git` on `PATH` (`the_git_on_path()`) to pass to `--git`; switching to `tddy_workspace_bins::git_stub::program()` and adding `test_bins = {"tddy-git-clone": ":tddy-git-clone"}` moved it onto `tddy-git-stub` and closed `docs/dev/todo/2026-12-22-bazel-tests-tddy-git-clone.md`. All 18 targets of `bazel/acceptance/restructuring-tests.txt` passed 20/20 parallel sandboxed runs (`360/360`, 0 flakes). (e) **Linux `--all` surfaces `#![cfg(target_os = "linux")]` tests macOS compiled to zero tests**: running all lists on Linux hit 3 compile failures in `tddy-supervisor` (`CARGO_BIN_EXE_tddy-supervisor`/`CARGO_TARGET_TMPDIR`) plus Linux-sandbox failures in `tddy-supervisor-unit` (`/` owned by uid 65534), `tddy-sandbox-cgroups` (cgroup v2 delegation, lesson 44), `tddy-process-capture`, and `tddy-remote-shell` (`dash` tty warning), recorded in `docs/dev/todo/2026-12-24-bazel-linux-sandbox-gaps.md`. (#1324)
61. **A host tool a test spawns by name is a third target kind, neither hermetic nor excluded.** The
    twelve qemu tests of `tddy-build-qemu`, `tddy-vm` and `tddy-vm-build` resolve `qemu-img` /
    `qemu-system-*` by walking `$PATH` (the nix dev shell's `pkgs.qemu`), so a hermetic `rust_test`
    can only fail or pass vacuously, and excluding them would have left the VM crates' real coverage
    on cargo forever. The macro's `nonhermetic_tests` gives each file its own
    `nonhermetic-test-<stem>` target tagged `external` (never cached: the host qemu's version is an
    input no action key sees), `no-sandbox` (the binary, its `share/qemu` firmware and `/dev/kvm`
    stay reachable) and `qemu`, selected and given the dev shell's `PATH` by `--config=qemu` in
    `.bazelrc`; Bazel fetches no qemu. Two consequences surprised: (a) the acceptance runner is
    hermetic by construction (`env -i`, nix-free `PATH`), so it cannot run these — its `qemu-test`
    directive builds the target, reports that it did not run it and names the `./dev bazel test
    --config=qemu …` command, rather than the list pretending to cover a run it forbids; (b) one of
    the twelve (`build_image_acceptance`) *skipped* when `qemu-img` was missing, which a non-hermetic
    target would have reported as a pass — a missing tool must be an assertion failure, so the skip
    is gone (cargo CI runs in the same nix shell that ships qemu). The VM crates also had no
    `BUILD.bazel` at all once their protobuf blocker closed: moving them is a `BUILD.bazel` each
    (lesson 5), a move from `_OFF_BAZEL` to `_ON_BAZEL` in the root `BUILD.bazel` (lesson 39), and
    nothing in `MODULE.bazel`. On the radxa board no `bazel`/`bazelisk` existed on the acceptance
    runner's `CLEAN_PATH` (nor in the nix shell); bazelisk was installed there and the gate ran:
    the hermetic list passes (23 tests, the twelve built-not-run), and all twelve qemu targets pass
    with the nix store's `qemu` (and `xorriso`, which four of them also spawn) on the forwarded
    `PATH`. Two host quirks from that run: sourcing the whole nix dev-shell env into the Bazel
    client breaks the exec-config build (`thiserror_impl` not found — the nix compiler env leaks
    into toolchain detection), so run the Bazel server from a clean env and forward only the tool
    directories; and a `PATH` without `qemu-img` makes `image_import_unit` fail with
    `qemu-img must be on PATH`, the loud failure the set promises. (feature/bazel-nonhermetic/qemu-tests)
62. **On Linux the test fixture's `sh` is dash, and dash without a tty is a different shell.** Two
    suites that pass on macOS (where `/bin/sh` is bash) failed on this Linux board for fixture
    reasons, not sandbox ones — both also failed with `--spawn_strategy=local`, which is the
    five-minute check that separates the two. (a) `tddy-remote-shell`'s one-shot wrapper runs
    `set -m` in the workspace shell the production argv names as `sh`; dash with no controlling
    tty prints `set: can't access tty; job control turned off` into the command's stderr and
    leaves the background command in the shell's own process group, so the watchdog and the
    drop-stop kill by `-pgid` miss (14 of 23 failed). A real workspace shell has a pty
    (`coder ssh`, `ssh -tt`) where dash job control works; the stand-ins now put a
    `workspace-sh/sh` resolving to `bash` first on `PATH`, a shell workspaces also ship as
    `sh`, making the simulated workspace shell deterministic across hosts — no production
    change. (b) `tddy-process-capture`'s stand-in tree was `cat <&0 &`: dash hands a background
    job `/dev/null` as stdin even under that explicit redirect (it names the fd being
    replaced), so the cat saw EOF and the tree died before the capture (`[sh] <defunct>` was
    all `ps` had left). Duplicating the pipe to fd 3 first (`exec 3<&0; cat <&3 &`) survives on
    dash and bash alike. Both targets pass 20/20 sandboxed runs here; the neighbouring
    `capture_budget` wall-clock assertion still flakes under `--runs_per_test=20` parallel load
    (2 of 20, untouched, not this lesson's scope). (fix/bazel-linux-sandbox-remote-shell-capture)
63. **The last stub node finds that not every marker is a stub gap.** (a) **Some markers record an environmental gate, not a capability**: the sandboxed-CLI tests carried `git-stub-merge` markers whose own TODO said "host git fails identically" under missing cgroup-v2 delegation — deleting the marker leaves the test gated exactly as before, and moving it would have bought nothing. Read the reason before sweeping a node into your scope. (b) **The behaviours a stub deliberately refuses become the product's contract, not backlog**: executing hooks (the stub runs no programs), speaking ssh/https transports, and serving the pack protocol to a real client are refused on purpose (refusal suite, remotes node); a test whose subject is one of those cannot be "moved onto the stub" without deleting what it tests — the closing node's job is to name that set precisely (file, count, verbs), not to pave over it. (c) **A scoped test harness must rebuild the workspace binaries the way `./test` does** (`tddy-coder-cli`, `tddy-tools-cli`, the sandbox runner, `tddy-askpass`, the stub, `--bins`): a daemon child resolves `tddy-tools` from `target/debug`, so a harness that builds only the tested crate reports "tool unavailable" for tests that have nothing to do with your change. (#1325)
64. **The last stub node closes the markers by separating ports from real-git interop, and drops the temporary Bazel test serialization.** (a) **Some markers record an environmental gate, not a capability**: the sandboxed-CLI tests carried `git-stub-merge` markers whose own TODO said "host git fails identically" under missing cgroup-v2 delegation — deleting the marker leaves the test gated exactly as before. Read the reason before sweeping a node into scope. (b) **The behaviours `tddy-git-stub` refuses by design (executing hooks, SSH/HTTPS transports, pack serving) split cleanly into ports vs. a tiny, fixed interop set**: tests that used `.git/hooks/post-checkout` / `pre-push`, unreachable HTTPS endpoints, or local `sshd` merely as test harnesses move onto injectable production ports (`WorktreeCut`, `ProjectCloner`, `StartClock` + `ManualStartClock`, `SessionGitOpRunner`, `PackSpawner`, `RemoteUrlResolver`) so they run deterministically on `tddy-git-stub` with zero hooks, zero live sshd, and zero real-time waits; the **7 tests** whose literal subject is real git wire/SSH/askpass/pack interop live in dedicated `tests/real_git_interop.rs` files behind `tddy_workspace_bins::git_stub::real_git_interop(<name>)`, whose allow-list (`REAL_GIT_INTEROP_TESTS`, len 7) is locked by `tddy-testing-commons/tests/host_git_marker_guard.rs` (`the_real_git_interop_set_lives_in_its_own_files_and_is_exactly_its_list`). (c) **Delete `host_git_until` and remove `bazel/rust.bzl`'s `--test-threads=1` (`serial_args`) workaround (lesson 48(i))**: with no marker flipping `TDDY_GIT_BIN` beside unmarked tests in the same binary, the strict guard (`no_test_runs_the_host_git_and_no_marker_remains`, verified with a negative control) passes and Bazel tests run in parallel again (`git-stub-merge.txt`, `restructuring-tests.txt`, and 10× runs of `test-git_stub`, `test-worker_concurrency_acceptance`, and `test-merge_conformance` all pass). (d) **Stub fixes surfaced by the final sweep**: `diffs/apply.rs`'s `side_content` used `span.end <= start || span.start >= end`, skipping pure-insertion spans (`span.start == span.end`) and silently dropping add/add rebase conflicts; `config.rs` now honours `GIT_CONFIG_COUNT` / `GIT_CONFIG_KEY_<i>` / `GIT_CONFIG_VALUE_<i>` for credential-helper wiring; and tests inside `packages/tddy-git-stub/tests/` must drive the stub in-process (`support::stub_git`), never `env!("CARGO_BIN_EXE_tddy-git-stub")`, because `packages/tddy-git-stub/BUILD.bazel` sets `git_stub = False`. (e) **A scoped cargo test harness must rebuild the workspace binaries the way `./test` does** (`tddy-coder-cli`, `tddy-tools-cli`, `tddy-remote-git-repo-cli`, `tddy-git-stub`, the sandbox runner, `tddy-askpass`): a daemon child resolves `tddy-tools` from `target/debug`, so a harness that builds only the tested crate reports "tool unavailable" for unrelated tests. (#1325)
65. **A crate that links a prebuilt native library (`webrtc-sys`) needs six small things, none of which is the library.** (a) **Pin the archive; the build script's env var is the only thing that stops a download.** `bazel/libwebrtc.bzl` is a module extension of four `http_archive`s by SHA-256 (the tag is the one `Cargo.lock`'s `webrtc-sys-build` hard-codes; a Bun test compares them), `//bazel:libwebrtc` selects one by `@platforms//os` + `@platforms//cpu` and exposes its directory as `WEBRTC_DIR`, and the annotation sets `LK_CUSTOM_WEBRTC=$${pwd}/$(WEBRTC_DIR)` with `build_script_data` and `build_script_toolchains`. The negative control (take the variable away) **succeeds** on a default sandbox, because the script downloads the archive; only `--sandbox_default_allow_network=false` makes it fail, naming the URL. Run it that way, and change the env var in the same edit (the action is cached otherwise). (b) **`CXXFLAGS` from `build_script_env` is appended after the cc toolchain's own flags** (rules_rust's `_merge_env_dict`), which is how `-std=c++20` beats the toolchain's `-std=c++17`; cc-rs's own `-std` comes before both and loses. (c) **A cxx bridge leaves symlinks in `OUT_DIR` that Bazel rejects** (`child … is a dangling symbolic link`): one points at `CARGO_MANIFEST_DIR`, which the runner empties after the script, the other is cxx.h's relative link into the `scratch` crate's stale sandbox. rules_rust's only remedy is a retain list that is a global build setting (`--@rules_rust//cargo/settings:cargo_manifest_dir_filename_suffixes_to_retain`: it changes every build script's cache key, and it could not name the second link); a **per-crate patch** (`patches` + `patch_args = ["-p1"]` in the annotation, the file exported from `//bazel`, label `@@//bazel:…`) that drops both links at the end of `build.rs` changes one crate, and cargo, which never sees the patch, is untouched. (d) **A prebuilt static library is the crate's `compile_data`, not a `cc_import` in its `deps`**: the build script prints `-l static=webrtc`, rustc bundles it into the `webrtc_sys` rlib, and a second copy handed to every dependent's link made 794 duplicate symbols in the one test that links the rlib and, in the others, loaded Objective-C objects through `-ObjC` without the frameworks only the rlib records (`Undefined symbols … AVFoundation`). A dependent's link line shows what happened (`bazel aquery` the `Rustc` action, or rerun it with `--verbose`; `--print link-args` on a toy binary shows rustc forwards `-framework` from an rlib's metadata). (e) **crate_universe's default `cxx_cc` (a native `cc_library` of `src/cxx.cc`) fails on a host whose active Xcode SDK is not the Command Line Tools one**: clang's dependency file lists `<Xcode SDK>/SDKSettings.json`, outside every builtin include directory (`unix_cc_configure.bzl` hard-codes the CLT SDK root), so `absolute path inclusion(s) found`. `--features=-dependency_file` alone is worse (the `.d` file is then missing); the target is overridden with `crate.annotation(crate = "cxx", additive_build_file_content = …)` as a `cc_library` with `features = ["-dependency_file", "no_dotd_file"]`, which needs `bazel_dep(rules_cc)` — one more reason it is there. (f) **macOS needs `-ObjC` on every link, and `build.rs`'s `cargo:rustc-link-arg=-ObjC` reaches them** (the `tddy-livekit` test links carry it, `aquery`), so no `select()` on `@platforms//os:macos` was needed. Also: a test that passes a `tempfile::tempdir()` path as "canonical" fails on macOS under cargo and Bazel alike (`/var` is a symlink): canonicalize it in the test (`tddy-worktree-service`'s two `primary_checkout_claim` tests). A dev-dependency that is also a normal dependency is a duplicate label (`dev_deps` lists only what `deps` does not); and the macro's `lib_compile_data` gives the library's compile a file outside the crate (`.config/livekit-server.image` for the testkit). (#1339)
66. **On Linux, Bazel's `linux-sandbox` user namespace leaves host root (`uid 0`) unmapped (`uid 65534`), and Ubuntu's `umask 0002` makes `0775` ancestors fail strict exec-root checks under both cargo and Bazel.** (a) **Real root-owned `/` checks cannot run inside `linux-sandbox` without weakening security**: `linux-sandbox` enters an unprivileged `CLONE_NEWUSER` namespace that maps only the caller's uid (`1000 -> 1000`), so host `uid 0` (owner of `/`, `/home`, `/tmp`) reads as overflow `uid 65534` (`nobody`). Every `tddy-supervisor` check that walks OS ancestors up to `/` (`SupervisorConfig::load`, `UsersFile::load`, `UsersWatch`, `bind_host_socket`, `resolve_exec` — 25 failing unit tests plus the 3 real-binary integration suites `supervisor_service_environment`, `supervisor_socket_handoff`, `supervisor_user_sockets`) rightly refuses `/`. Never weaken production code to accept `uid 65534`; instead, `tddy_rust_crate` gains `nonhermetic_tag` (default `"qemu"`) and `nonhermetic_unit_tests`, skipping those exact unit test names in `<name>-unit` and running them with `--exact` in a sibling `nonhermetic-<name>-unit` target (`tags = ["external", "no-sandbox", "nonhermetic", "host-root"]`, selected by `--config=host-root`). (b) **Check refusal tests for silent false positives**: 9 negative `policy::tests` (`Err(Denied)`) and `host_socket::tests::refuses_a_directory_that_is_a_symlink_and_leaves_its_target_alone` previously passed inside `linux-sandbox` only because the ancestor walk hit `uid 65534` on `/` before reaching the condition under test; asserting the fixture's ancestor chain loudly caught them, and all 35 real-OS-root unit tests now run in `nonhermetic-tddy-supervisor-unit` while the remaining 240 pure unit tests run hermetically in `tddy-supervisor-unit` (exact partition `240 + 35 + 1 skip = 276`). (c) **Ubuntu `umask 0002` creates `0775` checkout and Bazel cache dirs**: `policy::tests` failed 5/48 even under `--spawn_strategy=local` AND under `cargo test` on Ubuntu because `/mnt/data/mantas/Code` and `.cache/bazel-default` are `0775` (`mode & 0o022 != 0`). Probing `CARGO_TARGET_TMPDIR` → `XDG_RUNTIME_DIR` → `pw_dir` from `getpwuid` (which survives Bazel's `env -i` / `--incompatible_strict_action_env` where `HOME` is unset) with explicit `0700` dir creation — panicking loudly naming every rejected ancestor if none qualifies — fixes both cargo and Bazel. (d) **Delegated cgroup v2 jail tests (`tddy-sandbox-cgroups`: `jail_smoke`, `stdio_piping_acceptance`) need real host privileges (`Delegate=yes` or root)** — they fail with `Permission denied` even under `--spawn_strategy=local` on an unprivileged shell — so they become `nonhermetic_tag = "cgroups"` (`--config=cgroups`), while `tddy-sandbox-cgroups-unit`, `test-fs_port`, and `test-cgroups_spawn` stay hermetic. (e) **`scripts/bazel-acceptance.sh` supports `nonhermetic-test <tag> <label>` using bash-3.2 arrays** (macOS `/bin/bash` has no `declare -A`), building every non-hermetic target hermetically and printing its `bazel test --config=<tag>` command. All 7 hermetic targets pass 20/20 (140/140), all 4 `--config=host-root` targets pass 20/20 (80/80), and `--config=cgroups` fails loudly without `Delegate=yes`. (#1354)
69. **A test that applies its own macOS seatbelt profile is a `seatbelt` non-hermetic target, and most of the files lesson 51 left `excluded` pass that way; the ones that still fail do not fail from nesting.** (a) `nonhermetic_tests = […]` with `nonhermetic_tag = "seatbelt"` (lesson 66's mechanism) gives each file a `nonhermetic-test-<stem>` target tagged `external`, `no-sandbox`, `nonhermetic`, `seatbelt`; `.bazelrc`'s `test:seatbelt --test_tag_filters=seatbelt` selects them, and `scripts/bazel-acceptance.sh` runs a `nonhermetic-test seatbelt <label>` entry itself on macOS (`bazel test --config=seatbelt`, after the hermetic run; nothing comes from nix) and only builds it elsewhere. A first draft had its own `seatbelt_tests` kind and `seatbelt-test` directive; master generalised `nonhermetic_tag` while that draft waited, so the rebase kept master's mechanism and re-expressed seatbelt as a tag — **when a PR waits, re-read the macro before resolving: the conflict is a sign the mechanism moved, not a text to merge.** (b) **Probe every candidate with `--config=seatbelt` before moving it**: of 8 files lesson 51 and its TODOs excluded for a seatbelt profile, 3 passed (`profile_loopback_validity`, `seatbelt_confinement_acceptance`, `hermetic_build_action_acceptance`) and 5 still fail outside Bazel's sandbox — `sandbox_runner_behavior_acceptance` (the demo-TUI dimensions test), `sandbox_runner_spawn_smoke` (needs `tddy-tools`; the generic-pty ready marker never appears), `action_sandbox_acceptance` (needs `tddy-coder`, plus `sandboxed_bash_pty_action_streams_output`, undiagnosed), `declared_tools_workspace_jail_acceptance` (needs `rg`) and `sandbox_runner_stdio_acceptance` (a socket path longer than `SUN_LEN`, presumed) — so the TODOs now name those causes, not "nested seatbelt". Two files that need `tddy-tools` on Bazel were not probed. (c) **Take the operator-call out of the TODO when the repository already decided it**: lesson 51 left "a test tag that turns the sandbox off for exactly these targets" as the operator's decision; the `nonhermetic` family (lesson 66) is that tag, host-only, never cached, and loud when its prerequisite is missing. (#1355)
70. **A policy guard's lock is the shrink-only enforcement; the edge rule alone would accept a papering row.** (a) `guard.py`'s `_holds` checks kind-matching only, so a `T`-row on a test-only library-for-tests → deep edge silences the live problem (probed: a `T75 tddy-testing-commons → tddy-core` row in both files dropped the live list 9 → 8 with no complaint about the row itself) — the `MAY_STAY` lock is what forbids new rows, and the new-row and retired-number probes both fail on it (`The list may only shrink`, `A new row is forbidden`). A "forbidden edge" negative on the live graph therefore proves red-through-the-remaining-problems, not a row verdict; the row verdicts live in the small-graph Rule tests. (b) An `api/` subpackage is a Bazel package boundary: parent `glob`s don't cross it, so `api-cargo-files` is wired into both `<name>-cargo-files` and `package_files`, and `production_code_in` walks `crate_dir/api` beside `src/` (pinned by `disk_io_in_the_interface_is_reported_too`; Bazel test data arrive as symlinks, which the walk follows for files but never for directories). Cargo sees the same `api/` as a plain module via flat `#[path = "../api/mod.rs"]` dispatch with `#![allow(unexpected_cfgs)]` at the crate roots — the nested-dir form is unproven under Cargo. (c) Three macro facts: a Starlark function takes one `**kwargs` expansion per call, so `testonly` rides in as explicit named args; a `--cfg` the consumers need must come from `.bazelrc` (`extra_rustc_flag`), never per-target; and every `rust_test` is unconditionally `testonly`, else a data-dep on a testonly bin breaks analysis. (#1357)
71. **Moving `tddy-daemon-livekit` and `tddy-room-testkit` onto Bazel under the flat-dependency guard.** (a) **An `:api` target may not use a proc-macro crate**: `tddy_rust_api(crates = ["async-trait"])` fails analysis (`listed ... async_trait in its deps, but it is a proc-macro`) because the macro has no `proc_macro_deps`; `SessionTerminalBridge` is therefore written as `async_trait`'s own expansion (a `Pin<Box<dyn Future + Send + 'async_trait>>` method) and implementations keep writing `#[async_trait] impl`. (b) **A type an interface names must itself live in a library, contract or interface**: `WorktreeSource` (returns `tddy-daemon-kernel`'s `WorktreeSnapshot`) and `RoomRoster` (returns `tddy-service`'s `LiveKitRoomInfo`) name deep-module types, so they stay in the implementation; `RosterError` and its `From<RosterError> for Status` move together (orphan rule: under Bazel `RosterError` is foreign to the implementation crate). (c) **`has_api = True` already adds `:api` to the crate's deps**: listing `//packages/<crate>/api` again is a `duplicated in the 'deps' attribute` error. (d) **The guard rejects a deep module's test edge to another deep module's `-cargo-files`**: `tddy-agent-launch`'s `session_git_identity` reads `tddy-daemon-livekit`'s sources through `//:workspace-cargo-files` (root texts and files are allowed), not through `//packages/tddy-daemon-livekit:tddy-daemon-livekit-cargo-files`. (e) **Dev-dependencies unused by any test file are not Bazel edges to add**: `tddy-daemon-auth` lists `tddy-livekit` in `[dev-dependencies]` but only a doc comment names it, and the edge has no allowlist row, so `BUILD.bazel` omits it. (f) **Dead dependencies are deleted, not allowlisted**: `tddy-accounts` and `tddy-credentials` had 0 references in `src/` and `tests/`; removing them (and their `Cargo.lock` entries) cut rows `P111` and `T7`, and `P113` goes with the switch to `//packages/tddy-credential-sync/api`. (#1340)
72. **`test_bins` stages one directory for several packages, and a relative `CARGO_BIN_EXE_*` also breaks `cargo_bin_cmd!`, a relative `TDDY_GIT_BIN`, and every test that takes a binary-rooted path.** (a) `bazel/bin_dir.bzl`'s `workspace_bin_dir` rule symlinks `<name>` → each binary target into `<crate>-test-bin-dir`; `tddy_rust_crate(stage_test_bins = True)` (or two bin-only packages in `test_bins`) points `TDDY_WORKSPACE_BIN_DIR` at it, so `workspace_bin("tddy-tools")` finds `//packages/tddy-tools-cli:tddy-tools-cli` and `tddy-integration-tests` gets `tddy-coder` + `tddy-acp-stub` together (it is opt-in: a symlinked binary changes `current_exe()`, which sibling-binary lookups read, so single-package crates keep the package directory). (b) **`cargo_bin_cmd!("x")` expands to `env!("CARGO_BIN_EXE_x")`**: relative under Bazel, so 17 of 66 targets failed `No such file or directory` the moment the child got a `current_dir` (lesson 46c, now at 50 call sites): `assert_cmd::Command::new(tddy_workspace_bins::absolute_program(env!("CARGO_BIN_EXE_<bin>")))`, a no-op under cargo. (c) **`TDDY_GIT_BIN` is relative too** (`../_main/packages/tddy-git-stub/…`): a test that gives a child another working directory sets it absolute with `absolute_program`. (d) **Key order again (lesson 30)**: `session_hook_cli` compared a JSON rendering; it parses both sides now. (e) A test that `include_str!`s or reads at run time a sibling's `generated/` needs a filegroup (`//packages/tddy-workflow-recipes:generated-files`), and one that walks to `dev.daemon.yaml` needs `//:dev.daemon.yaml` as `test_data`; `tddy-zed-extensions`' `testkit` reads its fixtures at its package path, so `tests/fixtures` come as `test_data` of any crate that calls it (`:tddy-zed-extensions-cargo-files`). (f) The `//tools/flat-dependencies:guard_test` rows named in the PR body are the policy stack's own, none from the four CLI crates. (#1341)
73. **Splitting `:api` with proc-macros, extracting thin bridge binaries into `whole/` wiring parts, and three Linux Bazel bugs (`THIRD_PARTY_NOTICES`, `scratch`, `khronos_api`).** (a) **`tddy_rust_api` needs `proc_macro_crates`** when a port trait uses `#[async_trait::async_trait]`: passing `proc_macro_crates = ["async-trait"]` maps to `proc_macro_deps = ["@crates//:async-trait"]` (`//packages/tddy-screenshare/api:api`), while consumers use `#![allow(unexpected_cfgs)]` with `#[cfg(tddy_bazel_api)]` / `#[cfg(not(tddy_bazel_api))]` so both Cargo (`tddy_screenshare::api`) and Bazel (`tddy_screenshare_api::api`) compile cleanly. (b) **Thin binaries in `deep_module` crates move to `packages/<crate>/whole/` wiring parts** (`Cargo.toml` package `tddy-{rdp,vnc,ios-emulator}-whole` keeping `[[bin]]` names `tddy-rdp`, `tddy-vnc`, `tddy-ios-emulator` unchanged): this cuts `P202`, `P222`, `P390` down to 0 deep deps on all three libraries without `bin_deps` overrides, while `./release` and `scripts/dev-runtime-binaries.sh` build `-p tddy-ios-emulator-whole` (the substring `"tddy-ios-emulator"` still satisfies `dev_runtime_binaries.rs`). Keep an eye on `rdp_client.rs`-sized files (499 prod lines before edit): adding two import lines pushed it to 501; qualifying `crate::screenshare_api::` kept it at 499. (c) **An extensionless file at a package root (`THIRD_PARTY_NOTICES`) trips `tools/flat-dependencies/guard.py`**: `_is_file_target` checks `"/" in target or "." in target`, and `tddy_rust_crate` puts every `package_files` entry into `compile_data`, so `guard.py` saw `//packages/tddy-ios-emulator:tddy-ios-emulator -> //packages/tddy-ios-emulator:THIRD_PARTY_NOTICES` (`to_kind is None`) as an intra-package library edge; adding `"THIRD_PARTY_NOTICES"` to `_NOT_PACKAGE_FILES` in `bazel/rust.bzl` fixes it cleanly. (d) **On Linux `linux-sandbox`, `cxx-build` fails writing into read-only `scratch-1.0.9/_bs.out_dir`**: unlike macOS or `processwrapper-sandbox` (where GitHub CI ran), `linux-sandbox` bind-mounts input directories read-only, so `cxx_build::target::find_target_dir` falling back to `scratch::path("cxxbridge")` fails with `Read-only file system (os error 30)`. Setting `CARGO_TARGET_DIR` inside `OUT_DIR` (`$OUT_DIR/cxx-target`) before `cxx_build::bridges` in `bazel/webrtc-sys-out-dir.patch` and deleting `cxx-target` alongside the symlinks fixes `linux-sandbox` cleanly; pairing it with `#1362`'s bare `$(execpath @crates__cxx-1.0.194//:include/cxx.h)` `DEP_CXXBRIDGE1_HEADER` and `bazel/webrtc-sys-linux-cxx-driver.patch` (`--driver-mode=g++` for Linux `.so.init.c` shims, `962a73f31`) handles Linux `webrtc-sys` on hosts with `clang >= 21`. (e) **`khronos_api-3.1.0` (pulled in on Linux by `xcap` via `egl`/`gl_generator`) writes build-script sandbox absolute paths into `OUT_DIR/webgl_exts.rs`**: `rustc` fails with 36 missing `extension.xml` errors in its own sandbox; `bazel/khronos-api-relative-paths.patch` rewrites `build.rs` to emit `concat!(env!("CARGO_MANIFEST_DIR"), "/api_webgl/extensions/<ext>/extension.xml")`, compiling cleanly in `linux-sandbox` (building `tddy-livekit-screen-capture` on Linux still requires host `libpipewire-0.3-dev` and `libspa-0.2-dev` for `libspa-sys`). (#1342)
74. **Moving `tddy-session-lifecycle` (51 workspace deps, 140+ integration tests) onto Bazel.** (a) **No `:api` when every port names a deep module**: `SessionHandler` (tddy-service protos), `DaemonRpcFamilies` (`tddy-agent-launch`'s `LaunchSessions`) and `WorkQueueHandler` (`tddy-work-queue`) each name a deep module's types, which an interface may not depend on (lesson 71b); the one candidate left, `SessionError`, is no interface worth a target. The PR adds no deep-to-deep edge, so it needs no `:api` and no row. (b) **Cut a dead or test-only edge with a `tests-only` wiring part, not a row**: `tddy-coder` (`P283`) and `tddy-session-sync` (`P307`) were named by two test files only and `tddy-semantic-index` (`P301`) by none (the dependency only forwarded the `local-model` feature, which `tddy-agent-launch`, already a dependent, forwards now); the two files moved to `packages/tddy-session-lifecycle/whole/tools-cli-tests` (`wiring_tests_only`, `lib = False`, `testonly`, every dep in `dev_deps`), and `cli_spec_features_acceptance` shares the crate's `tests/agent_registry_support` and `tests/support` through `#[path = "../../../tests/..."]` plus `test_compile_data = ["//packages/tddy-session-lifecycle:tddy-session-lifecycle-cargo-files"]`. (c) **A hand-edited `Cargo.lock` for a new member is checked by Bazel's own splice**: a duplicate `[[package]]` or a dependency the lock does not list fails crate_universe with `specified twice` after minutes of `cargo fetch`; and a rebase over a policy PR that already did the same cut (`#1357`'s `tddy_actions::testing::a_tool_host_with_envs` injection) is faster by resetting to the base and copying only the new files than by resolving 47 conflicting call sites. (d) The first build of a crate with this fan-in costs ~2,000 actions (30 min cold on a loaded host), and each `Cargo.lock` change re-runs crate_universe's `cargo fetch` (tens of minutes when the index is cold): batch lockfile edits. (e) **`CARGO_BIN_EXE_<bin>` read at run time is runfiles-relative under Bazel**: a test that symlinks it into a stub `PATH` directory (`tool-bin/tddy-tools`) makes a dangling link, and the agent spec's resolution then reports `tool tddy-tools is unavailable` (60 of the first screen's 65 failures); `tddy_workspace_bins::bin_exe(name)` reads it absolute (else `workspace_bin`), and production code resolving its daemon's *toolchain* as the sibling of its own executable needs `test_run_env = {"TDDY_TOOLCHAIN_DIR": "<package>/<name>-test-bin-dir"}` — the staged `test_bins` directory. (f) **A clean Bazel environment exposes locale and timing bugs cargo's developer shell hides**: tmux without a UTF-8 locale prints a `-F` format's tabs as `_` (so `list-sessions` parsed nothing: fixed with `tmux -u`, which a systemd daemon needed too), and a tmux option set by a *later* invocation than `new-window` races a fast agent's exit (`server exited unexpectedly`: chain it with `;` in the same invocation). (g) **Find host-tool tests by taking the tools off `PATH`, not by grepping**: `--test_env=PATH=<a copy of /usr/bin without tmux, ssh, ssh-keygen, rg>` over the whole list named 23 files (16 `tmux`, 6 `ssh`, 1 `ssh-keygen`) for `nonhermetic_tests` under a new `host-tools` tag (`test:host-tools --test_env=PATH`), re-enabled 10 of the 11 files a grep had excluded, and surfaced three test races that a loaded run trips (`/bin/sleep` with no operand exits at once, an echo stub gone before it is looked up, a resume before the manager forgot the killed agent) and a fixed `$TMPDIR/feat-auth-owner` name a previous run had left behind — each fixed by waiting on the state, not a timer. (#1343)
75. **Moving `tddy-e2e` and `tddy-livekit-compat-tests` (both `wiring_tests_only`, so `testonly = True`): script tests read the repository root and run scripts from a copy of it, and two suites were racy under cargo too.** (a) Script-contract tests locate the repo root as `CARGO_MANIFEST_DIR/../..`, the runfiles root under Bazel, so every root file they read comes as `test_data` through one `testonly` `//:e2e-root-files` filegroup in the root `BUILD.bazel` (`install`, `release`, `test`, `web-dev`, `desktop-dev`, `publish.sh`, `*.yaml.production`, `scripts/dev-*.sh`, `scripts/package-deb.sh`, `.config/livekit-server.image`). Grep each test for what it reads (`the_script("test")` was missed by the first guess), and do not add `//:workspace-cargo-files` to a crate that reads no manifest. A single suite's extra input goes in `per_test_data` (`install_supervisor` reads `//packages/tddy-coding-agent-specs:specs`). (b) **Bazel's `test-setup.sh` puts `.` first on `PATH`**, so `install`, run from a temp checkout holding the repo's `install` script, resolved its own `install -m 0755` to itself (`Unknown option: -m`, 47 failures across `install_script`, `install_supervisor` and `sandbox_runner_shipping_acceptance`): the tests hand the child `tddy_e2e::test_util::path_without_relative_entries()` as `PATH` (the same value under cargo). (c) **`CARGO_MANIFEST_DIR` is relative**, so a test that runs `source <repo>/scripts/dev-process.sh` from another directory needs `std::path::absolute` on the root (lesson 46c again). (d) **A killed process its reaper has not collected is a zombie, and `kill -0` still reports it**: under `linux-sandbox` a disowned leftover is reparented inside the test's pid namespace, so `dev_process_script`'s liveness check reads `ps -o stat=` and counts `Z` as gone. (e) **Two races that only load exposed, fixed with signalling**: `grpc_full_workflow` started its presenter with an initial prompt *and* sent `SubmitFeatureInput`, which the running workflow took as an answer to whichever question was open (19, 23 or 27+ transitions by schedule; the test had grown `SHORT`/`LONG` expected lists to tolerate it): it now starts with `None` and asserts the one 19-transition sequence. `stdio_remote_control_acceptance` probed a free port, released it and passed it to `tddy-coder --grpc`, and under load a parallel test took it: the child now binds `--grpc 0` and the test reads the bound address it logs (`gRPC server listening on <addr>`, now the bound address rather than the requested port) from `<session-dir>/logs/debug.log` — in `--stdio` mode `log` output goes to `debug.log`, not to the redirected `stdio_stderr.log`. (f) `tddy-e2e` is built with `crate_features = ["default", "livekit"]` (lesson 15) and stages `tddy-coder` and `tddy-demo` with `stage_test_bins` (lesson 72); `tddy-livekit-compat-tests` declares no `dev_deps`, since only `livekit_test_placement` and the library unit run and its 25 LiveKit-container suites are `excluded_tests`. (g) **A rebase can carry a stale manifest hunk**: an old planning commit still held a `tddy-agent-launch/Cargo.toml` edit naming the deleted `tddy-test-hosts`, and crate_universe failed with `failed to read …/packages/tddy-test-hosts/Cargo.toml`; diff the branch against its base for files the node does not own before the first build. A cold crate_universe splice runs `cargo fetch` straight against index.crates.io, not through the downloader proxy, and can stall on large crates (`aws-lc-sys`, `windows`): copying the `.crate` from the local proxy into the extension's `.cargo_home/registry/cache/index.crates.io-*/`, SHA-256 checked against `Cargo.lock`, unblocks it. (#1344)
80. **Hermetic Linux C/C++ toolchain (`bazel_cc_hermetic`) and Bazel-delivered PipeWire/SPA/libclang remove every host compiler and dev-lib requirement on Linux.** (a) **Register `bazel_cc_hermetic` (`b7d08c050f69ff80b3ee66dc7b5e1ef5fdaa93e2`) for Linux only; lock it with `common:linux --repo_env=BAZEL_DO_NOT_DETECT_CPP_TOOLCHAIN=1`**: `linux-x86_64` uses Chromium's prebuilt Clang 24 (59 MB) + `debian_bullseye_amd64` sysroot (19 MB); `linux-aarch64` uses official LLVM 21.1.8 ARM64 (Chromium publishes no `Linux_arm64` clang) + `debian_bullseye_arm64` sysroot (18 MB); lazy per-host downloads mean x86_64 never fetches ARM64 and vice versa. macOS has no `cc.target` and keeps its detected Xcode/CLT toolchain (Apple frameworks, `-ObjC`). (b) **Two `cxx_cc` differences between macOS and Linux**: `features = ["-dependency_file", "no_dotd_file"]` is macOS-only (under `bazel_cc_hermetic`, `-dependency_file` suppressed `.d` emission and failed `error while parsing .d file`), so it is `select()`ed on `@platforms//os:macos`; and on Linux, `cxx` is used only by `webrtc-sys` and `libwebrtc`, where `webrtc-sys/build.rs` compiles `src/cxx.cc` itself against `libwebrtc`'s hermetic `libc++` (`std::__Cr`), so `cxx_cc`'s `srcs` are `[]` on Linux via `select()` to prevent `ld.lld` duplicate-symbol errors against `libstdc++`. (c) **Every host `pkg-config` / `/usr/include` / `/usr/lib` / `/usr/local/cuda` leak silently poisons a hermetic sysroot**: `webrtc-sys/build.rs` ran host `pkg-config` (adding `-I /usr/include`, shadowing Bullseye's `stdint.h`) and probed `/usr/local/cuda/include` — `bazel/webrtc-sys-linux-cxx-driver.patch` drops the redundant `pkg_config` loop (relying on `add_gio_headers`) and adds `--driver-mode=g++`, while `build_script_env` sets `PKG_CONFIG`, `CUDA_HOME`, and `LK_JETSON_MMAPI_DIR` to `/nonexistent`. Similarly, `khronos-egl`, `wayland-sys`, and `yeslogic-fontconfig-sys` (pulled in by `tddy-e2e`/`font-kit`) ran host `pkg-config`, emitting `-L /usr/lib/x86_64-linux-gnu` so `ld.lld` mixed Ubuntu 24.04 glibc 2.39 with Bullseye's `Scrt1.o` (`__libc_csu_init` / `__libc_csu_fini` undefined) — `bazel/khronos-egl-no-pkg-config.patch`, `bazel/wayland-sys-no-pkg-config.patch`, and `bazel/yeslogic-fontconfig-sys-no-pkg-config.patch` link by bare library name so `--sysroot` resolves them cleanly (including `libfontconfig.so`'s transitive `libexpat.so.1`; `readelf` shows max `GLIBC_2.25`, 0 host `/usr/lib` in 137 scanned `_bs.{linksearchpaths,flags}`). `freetype-sys` (`PKG_CONFIG=/nonexistent`) and `libz-sys` (`LIBZ_SYS_STATIC=1`, `PKG_CONFIG=/nonexistent`) are forced onto their bundled C builds under hermetic Clang. (d) **PipeWire `0.3.65`, SPA `0.2`, XCB, X11, GLib, EGL, GBM, Wayland, Fontconfig, FreeType, Expat, XKB, and ALSA all ship inside Chromium's `debian_bullseye_{amd64,arm64}` sysroots**: `bazel/linux_sysroot.bzl` exposes `SYSROOT_DIR`/`SYSROOT_TRIPLET` (empty on macOS) and `SYSTEM_DEPS_*_NO_PKG_CONFIG=1` bypasses host `pkg-config` in `libspa-sys`, `libspa`, and `pipewire-sys`. For `bindgen`, `bazel/libclang.bzl` unpacks 13 pinned Debian Bullseye `.deb`s (`libclang1-11` + `libllvm11` + `libclang-common-11-dev` + runtime closure) using pure stdlib Python `ar`+`tarfile` (no host `dpkg-deb`), stages a flat `flat_lib/` with `libclang.so -> libclang-11.so.1`, and passes `LIBCLANG_PATH`, `LD_LIBRARY_PATH`, and `BINDGEN_EXTRA_CLANG_ARGS`. `libspa-sys/build.rs` also baked compile-time `env!("CARGO_MANIFEST_DIR")` (gone at build-script run time); `bazel/libspa-sys-manifest-dir.patch` changes it to `cc.include(".")`. All 11 Linux-reached native `pkg-config`/`system-deps` build scripts (`freetype-sys`, `yeslogic-fontconfig-sys`, `libz-sys`, `libsqlite3-sys`, `onig_sys`, `zstd-sys`, `libspa-sys`, `pipewire-sys`, `wayland-sys`, `khronos-egl`, `webrtc-sys`) pass with `--action_env=PATH=/nonexistent --action_env=PKG_CONFIG_PATH=`. (e) **Run the negative control against each crate's own `_bs` and library target, named by crate_universe's canonical repository** (`@@rules_rust++crate+crates__<name>-<Cargo.lock version>//:_bs` plus the library, whose name is the crate's `[lib]` name: `yeslogic-fontconfig-sys` 6.0.1's is `fontconfig_sys`): the changed action environment changes every build-script action key, so each script really re-runs with no `PATH` (none was a cache hit), and linking binaries afterwards with `readelf -V` (max `GLIBC_2.25` over the screen-capture binary and all 25 `tddy-e2e` binaries) proves no host glibc reached a link. (#1369)
81. **The first consumer of `stage_test_bins` outside the crate that built it, and a host whose C toolchain is gcc cannot build the webrtc graph at all.** (a) `tddy-agent-launch`'s `real_git_interop` finds `tddy-askpass` and `tddy-tools` with `workspace_bin`: with `test_bins = {"tddy-askpass": "//packages/tddy-askpass:bin-tddy-askpass", "tddy-tools": "//packages/tddy-tools-cli:tddy-tools-cli"}` and `stage_test_bins = True` (lesson 72), the staged `<crate>-test-bin-dir` holds both under their binary names, and the test needs no host binary and no non-hermetic tag (its `sshd`/`ssh-keygen`/`ssh-agent` come from the sandbox's `/usr/bin`, as the sibling ssh suites already rely on). (b) **The whole `tddy-tools-cli` graph is unbuildable on a host whose auto-detected C toolchain is gcc**: `webrtc-sys`' build script refuses anything but clang >= 21 ("`/usr/bin/gcc` does not define `__clang_major__`"), and the repository assumes the host toolchain is clang (`MODULE.bazel`: "Bazel hands the script its C toolchain's `clang` as `CXX`"). On the Linux arm64 board (gcc only on the acceptance PATH; the nix clang does not count, and feeding it through `CC` makes crate_universe resolve a second repository instance whose `thiserror` then fails with `can't find crate for thiserror_impl`), the target and everything staging `tddy-tools` fails at that build script while the rest of the crate's list passes. Verify such a change on a clang host or in CI, and say which host ran it; do not paper over the toolchain with a `CC` shim in the worktree. (this PR)
