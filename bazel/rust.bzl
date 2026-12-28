"""tddy_rust_crate: one Cargo package as Bazel targets, the way cargo builds and tests it.

See docs/dev/guides/bazel.md and .agents/skills/migration-to-bazel/SKILL.md.
"""

load("@crates//:defs.bzl", "all_crate_deps")
load("@rules_rust//cargo:defs.bzl", "cargo_build_script")
load("@rules_rust//rust:defs.bzl", "rust_binary", "rust_library", "rust_test")
load(":bin_dir.bzl", "workspace_bin_dir")

# Files of a package that are never build inputs.
_NOT_PACKAGE_FILES = [
    "BUILD.bazel",
    "THIRD_PARTY_NOTICES",
    "target/**",
    "node_modules/**",
]

def _with_tags(attrs, tags):
    return dict(attrs, tags = (attrs.get("tags") or []) + tags)

def _without(files, removed):
    """`files` minus `removed`, in order (a dict lookup: a large package has thousands of files)."""
    gone = {f: True for f in removed}
    return [f for f in files if f not in gone]

_GIT_STUB = "//packages/tddy-git-stub:bin-tddy-git-stub"

# The version every workspace manifest declares, compiled in as `CARGO_PKG_VERSION` as cargo does (rules_rust's
# default is "0.0.0", which the shipped binaries would report). `scripts/release-build-ci.test.ts` holds it to
# the manifests.
_VERSION = "0.1.0"

# What a `cargo check`, the `rustfmt` after it, a `cargo clippy` and a `cargo doc` need, all from the toolchain's own
# repositories: `bin/{cargo,cargo-clippy,rustc,rustdoc,rustfmt}` and the libraries `rustc` finds relative to itself.
_TOOLCHAIN = [
    "@rules_rust//rust/toolchain:current_cargo_clippy_files",
    "@rules_rust//rust/toolchain:current_cargo_files",
    "@rules_rust//rust/toolchain:current_rustc_files",
    "@rules_rust//rust/toolchain:current_rustc_lib_files",
    "@rules_rust//rust/toolchain:current_rust_stdlib_files",
    "@rules_rust//rust/toolchain:current_rustdoc_files",
    "@rules_rust//rust/toolchain:current_rustfmt_files",
]

def tddy_rust_api(crate_name, crates = [], deps = [], proc_macro_crates = [], dev_crates = [], edition = "2021"):
    """The `:api` subpackage of a crate (docs/dev/guides/flat-dependencies.md § Interfaces).

    Declares `rust_library(name = "api")` with the contract root `lib.rs` (`#[path = "mod.rs"]
    pub mod api;`) and the contract `mod.rs` and its submodules, plus the `api-cargo-files` filegroup
    the parent package wires into its Cargo file groups. The target holds only port traits, value
    types, events and errors: it depends on the third-party crates it names in `crates` (mapped to
    `@crates//:<name>`, versioned where the universe resolves several, e.g. `"thiserror-2.0.18"`),
    the third-party proc-macro crates in `proc_macro_crates` (mapped to `@crates//:<name>` as
    `proc_macro_deps`), and the workspace labels in `deps`, never on an implementation. Code in
    `api/` reaches only `crate::api::...` and those deps: reaching into the parent's `src/` fails
    the build, which is the check the separate Cargo package of the source gives.

    `api-unit` runs the in-crate `#[cfg(test)]` tests, as `<name>-unit` does for a crate, with the
    third-party crates that only they use in `dev_crates`. Every `:api` has it, also one without
    tests: a test added later runs at once (`//tools/flat-dependencies:api_unit_tests_test`).
    """
    native.filegroup(
        name = "api-cargo-files",
        srcs = native.glob(["**"], exclude = _NOT_PACKAGE_FILES),
        visibility = ["//visibility:public"],
    )
    rust_library(
        name = "api",
        crate_name = crate_name + "_api",
        srcs = native.glob(["**/*.rs"]),
        crate_root = "lib.rs",
        deps = ["@crates//:" + name for name in crates] + deps,
        proc_macro_deps = ["@crates//:" + name for name in proc_macro_crates],
        edition = edition,
        version = _VERSION,
        visibility = ["//visibility:public"],
    )
    rust_test(
        name = "api-unit",
        crate = ":api",
        deps = ["@crates//:" + name for name in dev_crates],
        env = {"TDDY_PROCESS_PER_TEST": "1"},
        edition = edition,
        version = _VERSION,
        testonly = True,
    )

def tddy_rust_crate(
        name,
        deps = [],
        dev_deps = [],
        proc_macro_deps = [],
        crate_features = [],
        bins = {},
        bin_unit_tests = [],
        examples = {},
        lib = True,
        excluded_tests = [],
        nonhermetic_tests = [],
        nonhermetic_unit_tests = [],
        nonhermetic_tag = "qemu",
        unit_test_skips = [],
        unit_tests = True,
        test_data = [],
        per_test_data = {},
        test_compile_data = [],
        lib_compile_data = [],
        test_run_env = {},
        test_bins = {},
        stage_test_bins = False,
        test_toolchain = False,
        test_rust_analyzer = False,
        per_test_attrs = {},
        git_stub = True,
        build_script = False,
        build_deps = [],
        build_script_srcs = [],
        build_script_data = [],
        build_script_link_crates = [],
        protoc = False,
        rustc_env = {},
        edition = "2021",
        has_api = False,
        testonly = False,
        testonly_bins = [],
        e2e_rig = False,
        link_flags = [],
        link_files = [],
        visibility = ["//visibility:public"]):
    """Declares the Bazel targets of the Cargo package in the calling BUILD.bazel's directory.

    Targets, for a package named `name` (its Cargo name, dashes kept):

    - `name` — the `rust_library` (crate name with `_`); for a bin-only package (`lib = False`), the
      `rust_binary` of its single `[[bin]]`. A package with neither (`lib = False`, no `bins`) has only its `test-<stem>` targets.
    - `bin-<bin>` — a `rust_binary` per entry of `bins` (Cargo `[[bin]]` name → its source file).
    - `example-<name>` — a `rust_binary` per entry of `examples` (`examples/<name>.rs`), with the dev-dependencies
      cargo gives an example, so `testonly`.
    - `<name>-unit` — the in-crate `#[cfg(test)]` tests (`cargo test --lib`).
    - `test-<stem>` — one `rust_test` per `tests/<stem>.rs` (`cargo test --test <stem>`); files under
      `tests/<dir>/` are support modules shared by every integration test.

    Third-party dependencies come from Cargo.toml through crate_universe (`all_crate_deps`), so only
    workspace dependencies are listed here, by label.

    Tests run from the runfiles root with the package's files as data and `CARGO_MANIFEST_DIR` set to
    the package path relative to it, so `env!("CARGO_MANIFEST_DIR")` names a directory that exists
    when the test runs. Runfiles are symlinks: a walk must follow a symlinked file to see it.

    Every test is marked `TDDY_PROCESS_PER_TEST=1`: `//bazel/test_runner` gives each a process of its
    own, so `#[serial]` orders nothing (`docs/dev/guides/bazel.md`, One process per test).

    Args:
        name: the Cargo package name.
        deps: workspace crates the package depends on (labels).
        dev_deps: workspace crates only the tests depend on (labels).
        proc_macro_deps: workspace proc-macro crates (labels).
        crate_features: the package's own features as cargo resolves them for the workspace.
        bins: Cargo `[[bin]]` name → source file, for a package that has a library too.
        lib: False for a bin-only package; `bins` then holds its one binary.
        bin_unit_tests: names of `bins` whose own `#[cfg(test)]` tests (`cargo test --bin <name>`) get a target,
            `bin-<name>-unit`. Without one neither Bazel nor the lint compiles them.
        examples: Cargo example name → source file. The package needs a library.
        excluded_tests: `tests/<stem>.rs` files left out of Bazel; each is named in a TODO.
        nonhermetic_tests: `tests/<stem>.rs` files that require host capabilities Bazel's sandbox
            cannot provide (e.g. `qemu-img` / `qemu-system-*` — on Linux the QEMU of `//bazel:qemu`,
            on macOS the host's —, a real
            root-owned `/` outside `linux-sandbox`'s unprivileged user namespace, or a delegated
            writable cgroup v2 subtree). Each gets a separate `nonhermetic-test-<stem>` target
            tagged `external` (never cached), `no-sandbox`, `nonhermetic`, and its capability,
            run with `bazel test --config=<capability>`; no hermetic `test-<stem>` is declared
            for the file. A missing prerequisite fails the test loudly and never skips. A list gives
            every file `nonhermetic_tag`; a dict `tests/<stem>.rs` → capability names one per file,
            or a list of them for a test that needs a different one per platform.
        nonhermetic_unit_tests: exact in-crate `#[cfg(test)]` test names (`module::tests::fn_name`)
            that require `nonhermetic_tag`. Skipped in the hermetic `<name>-unit` target and run
            together (with `--exact`) in a sibling `nonhermetic-<name>-unit` target tagged
            `external`, `no-sandbox`, `nonhermetic`, and `nonhermetic_tag`.
        nonhermetic_tag: capability tag on `nonhermetic-<name>-unit` and on the `nonhermetic-test-*`
            targets of a `nonhermetic_tests` list (default `"qemu"`), matching `--config=<tag>` in `.bazelrc`.
        unit_test_skips: in-crate test names (substring filters) skipped under Bazel; each in a TODO.
        unit_tests: False when the in-crate tests cannot build under Bazel (they import a crate that is
            not on Bazel): no `<name>-unit` target; the integration tests are unaffected. Name it in a TODO.
        test_data: labels of files outside this package that its tests read at run time (a test that
            reads a sibling package through `CARGO_MANIFEST_DIR/..`); they land in the runfiles at their
            package paths, where that relative path finds them.
        per_test_data: `tests/<stem>.rs` → list of extra `data` labels added to that one integration
            test only (avoids replicating large filegroups like `//:workspace-cargo-files` across 100+
            test runfiles trees when only one guard test reads sibling crates).
        test_toolchain: True for tests whose code spawns `cargo` or `rustfmt` by name (the restructure engine's
            compile gate and tidy): the Rust toolchain's own `cargo`, `cargo-clippy`, `rustc`, `rustdoc`, std and
            `rustfmt` join the test data and `TDDY_TOOLCHAIN_CARGO`, `_CARGO_CLIPPY`, `_RUSTC`, `_RUSTDOC` and
            `_RUSTFMT` name them by runfiles path. The test calls
            `tddy_workspace_bins::toolchain::toolchain_on_path()` once, which makes that directory absolute and puts it
            first on `PATH` (a no-op under cargo). Never the host's or nix's tools (`#bazel-rust-2` 21/21).
        test_rust_analyzer: True for tests that drive a language server (needs `test_toolchain`): the pinned
            rust-analyzer of the Rust release (`bazel/rust_analyzer.bzl`) and that release's `rust-src` join the
            test data, and `TDDY_TOOLCHAIN_RUST_ANALYZER` and `_RUST_SRC` name them by runfiles path, which
            `toolchain_on_path()` puts in place. Never a rust-analyzer of the host.
        per_test_attrs: `tests/<stem>.rs` → further attributes of that one `test-<stem>` target, such as `tags`
            (what it reserves of the machine) and `timeout`.
        git_stub: whether the tests run against the stub git (`#bazel-rust-2` 8/19): `tddy-git-stub` joins
            every test target's `data` and `TDDY_GIT_BIN` names it. `False` only on the stub's own
            targets, which cannot depend on themselves.
        test_run_env: environment variables the tests run with; values take `$(rlocationpath <label>)`
            for a label in `test_data` (a test that runs a tool, with `CARGO` naming the toolchain's
            cargo). Separate from `rustc_env`, which is compile-time.
        test_bins: binaries the tests start: Cargo binary name → its target label. Each label joins the data
            of every test target and `CARGO_BIN_EXE_<name>` is set at compile time to its runfiles path
            (relative to the runfiles root, where the tests run: a test that changes its child's working
            directory resolves it first). A label whose target is named like the binary (a bin-only package,
            `//packages/tddy-acp-stub`) alone sets `TDDY_WORKSPACE_BIN_DIR` at run time to its package's
            directory, which is where `tddy_workspace_bins::workspace_bin(<name>)` looks. Binaries of several packages, or a
            target not named like its binary, are staged as `<name>` symlinks in one `<crate>-test-bin-dir` directory
            (`bazel/bin_dir.bzl`) that `TDDY_WORKSPACE_BIN_DIR` names instead.
        stage_test_bins: True when the tests find binaries with `workspace_bin` and `test_bins` names a target not called like its binary
            (`tddy-tools` is `//packages/tddy-tools-cli:tddy-tools-cli`): the symlink directory is staged even for one package.
            It is implied by `test_bins` naming bin-only packages of more than one package.
        build_script: True for a package with a `build.rs`: it runs as a `cargo_build_script` (its
            build-dependencies from `[build-dependencies]`, the package's files as data) and its
            `OUT_DIR` output feeds the library and every test, as under cargo.
        build_deps: workspace crates the build script depends on (labels), next to its `[build-dependencies]`
            from crates.io (a build script that links `tddy-codegen`'s service generator).
        build_script_srcs: further sources of the build script: the modules behind its `#[path]` attributes
            and the files it `include_str!`s, which Cargo finds beside `build.rs`.
        build_script_data: files outside this package the build script reads at run time.
        build_script_link_crates: crates.io dependencies (`@crates//:<name>`) with a Cargo `links` key
            whose `cargo:<key>=<value>` lines the build script reads as `DEP_<LINKS>_<KEY>`, as cargo
            gives them to a direct dependent (`tauri-build` reads `DEP_TAURI_DEV` and every Tauri
            plugin's permission files). Named rather than taken from all normal dependencies, so no
            other build script gains inputs.
        protoc: True when the build script compiles .proto files: `PROTOC` names the protoc of the
            registered proto toolchain (`//bazel:protoc`), so no protoc comes from nix or `PATH`.
        lib_compile_data: files the library (and its binaries) read at compile time with `include_str!`/`include_bytes!` from outside the package (a file at the repository root, exported by the root BUILD.bazel); the `<name>-unit` target compiles the same sources and takes them too.
        test_compile_data: files an integration test reads at compile time with `include_str!`/`include_bytes!` from outside the package (a sibling's `-cargo-files` filegroup), given to the `test-<stem>` targets only.
        rustc_env: extra compile-time environment for every target.
        edition: the Rust edition.
        has_api: True when the package has an `api/` subpackage (`tddy_rust_api`): the library
            depends on `:api`, and `api-cargo-files` joins the `<name>-cargo-files` filegroup and
            the test runfiles, so the contract ships with the package's Cargo files (a directory
            with a BUILD.bazel is a subpackage the parent's globs do not see behind). No
            `_drop_upgraded_apis` yet: nothing swaps an `:api` for an implementation in a
            `dev_deps` today (it would be a `T` row, and E0464 when the swap lands).
        testonly: True for the library and binaries of the crate (libraries for tests and wiring
            nodes tested only, whose edges the guard reads as test-only). Every `rust_test` is
            `testonly` unconditionally — a test is only ever run, and only a `testonly` target may
            depend on a `testonly` library — so marking the twelve crates breaks no consumer: a
            program or library that depends on one fails the analysis instead, which is the refusal
            the policy wants.
        testonly_bins: binary names (keys of `bins`) that are `testonly` while the rest of the
            crate is not (test fixtures living in a deep module, e.g. `fake_lsp` in `tddy-lsp`).
        e2e_rig: True for a package with the class `e2e_rig` (docs/dev/guides/flat-dependencies.md): its tests drive the
            programs of `test_bins` from outside. Each gets the tag `e2e`, by which CI runs it when one of those programs
            changed (scripts/bazel-affected.ts). The guard compares this with the class.
        link_flags: `rustc_flags` of every binary and test: a package whose link needs a sysroot of its own (`tddy-desktop`'s
            `bazel/linux_desktop_link.bzl`). The library takes none: compiling it links nothing.
        link_files: the files those flags name.
        visibility: visibility of the library and binaries.
    """
    crate_name = name.replace("-", "_")

    # What cargo reads to find a package's targets, for the tests that run `cargo metadata` over the
    # workspace or read a sibling crate's sources (`test_data = ["//packages/<krate>:<krate>-cargo-files"]`).
    # Every pattern may match nothing (lesson 7: a package with no `benches/` has none).
    # With `has_api` the contract ships too: `api/` is a Bazel subpackage of its own (it has a
    # BUILD.bazel), so the parent's globs do not see behind it — the `api-cargo-files` filegroup
    # wires its sources into both Cargo file groups here.
    api_files = ["//" + native.package_name() + "/api:api-cargo-files"] if has_api else []
    native.filegroup(
        name = name + "-cargo-files",
        srcs = native.glob(
            ["Cargo.toml", "build.rs", "src/**", "tests/**", "benches/**", "examples/**"],
            allow_empty = True,
        ) + api_files,
        visibility = ["//visibility:public"],
    )

    srcs = native.glob(["src/**/*.rs"], allow_empty = not lib and not bins)
    e2e_tags = ["e2e"] if e2e_rig else []
    package_files = native.glob(["**"], exclude = _NOT_PACKAGE_FILES) + api_files
    compile_data = _without(package_files, srcs) + lib_compile_data

    api_dep = ["//" + native.package_name() + "/api:api"] if has_api else []

    normal_deps = all_crate_deps(normal = True) + deps + api_dep
    if build_script:
        cargo_build_script(
            name = name + "-build-script",
            srcs = ["build.rs"] + build_script_srcs,
            compile_data = build_script_srcs,
            crate_root = "build.rs",
            deps = all_crate_deps(build = True) + build_deps,
            link_deps = ["@crates//:" + crate for crate in build_script_link_crates],
            proc_macro_deps = all_crate_deps(build_proc_macro = True),
            data = package_files + build_script_data,
            tools = ["//bazel:protoc"] if protoc else [],
            build_script_env = {"PROTOC": "$(execpath //bazel:protoc)"} if protoc else {},
            crate_features = crate_features,
            edition = edition,
            version = _VERSION,
            rustc_env = rustc_env,
        )
        normal_deps = normal_deps + [":" + name + "-build-script"]
    elif protoc:
        fail("protoc = True needs build_script = True")
    elif build_script_link_crates:
        fail("build_script_link_crates needs build_script = True")
    elif build_script_data:
        fail("build_script_data needs build_script = True")
    normal_proc_macros = all_crate_deps(proc_macro = True) + proc_macro_deps
    test_deps = all_crate_deps(normal_dev = True) + dev_deps
    test_proc_macros = all_crate_deps(proc_macro_dev = True)

    # At test run time the working directory is the runfiles root, where the package sits at its path.
    test_env = dict(rustc_env)
    test_env["CARGO_MANIFEST_DIR"] = native.package_name()
    run_env = dict(test_run_env)
    # Every test the macro declares runs through //bazel/test_runner, which gives each test a
    # process of its own, as cargo nextest does (bazel/test_runner/src/main.rs).
    run_env["TDDY_PROCESS_PER_TEST"] = "1"
    bin_data = []
    bin_dirs = {}
    for bin_name, bin_label in test_bins.items():
        bin_data.append(bin_label)
        test_env["CARGO_BIN_EXE_" + bin_name] = "$(rootpath %s)" % bin_label
        # A test that reads it with `std::env::var_os` at run time (not `env!`) needs it in the run environment too.
        run_env["CARGO_BIN_EXE_" + bin_name] = "$(rootpath %s)" % bin_label
        bin_target = native.package_relative_label(bin_label)
        if bin_target.name == bin_name:
            bin_dirs[bin_target.package] = bin_name
    if len(bin_dirs) == 1 and not stage_test_bins:
        # A bin-only package named like its binary: `workspace_bin` finds it in that package's directory.
        for bin_dir in bin_dirs:
            run_env["TDDY_WORKSPACE_BIN_DIR"] = bin_dir
    elif stage_test_bins or len(bin_dirs) > 1:
        # Binaries of several packages, or a target not named like its binary (`tddy-tools` is `//packages/tddy-tools-cli`'s
        # `tddy-tools-cli`): stage `<name>` symlinks to all of them in one directory (`#bazel-rust-3` 3/10).
        workspace_bin_dir(
            name = name + "-test-bin-dir",
            bins = {label: bin_name for bin_name, label in test_bins.items()},
            testonly = True,
        )
        bin_data.append(":" + name + "-test-bin-dir")
        run_env["TDDY_WORKSPACE_BIN_DIR"] = native.package_name() + "/" + name + "-test-bin-dir"

    if test_toolchain:
        test_data = test_data + _TOOLCHAIN
        run_env["TDDY_TOOLCHAIN_CARGO"] = "$(rlocationpath @rules_rust//rust/toolchain:current_cargo_files)"
        run_env["TDDY_TOOLCHAIN_RUSTC"] = "$(rlocationpath @rules_rust//rust/toolchain:current_rustc_files)"
        run_env["TDDY_TOOLCHAIN_CARGO_CLIPPY"] = "$(rlocationpath @rules_rust//rust/toolchain:current_cargo_clippy_files)"
        run_env["TDDY_TOOLCHAIN_RUSTDOC"] = "$(rlocationpath @rules_rust//rust/toolchain:current_rustdoc_files)"
        # `rustfmt` has no one-file target: every file of it, from which the helper picks `rustfmt`.
        run_env["TDDY_TOOLCHAIN_RUSTFMT"] = "$(rlocationpaths @rules_rust//rust/toolchain:current_rustfmt_files)"

    if test_rust_analyzer:
        if not test_toolchain:
            fail("test_rust_analyzer needs test_toolchain = True: rust-analyzer runs cargo and rustc")
        src_manifest = "@rust_src//:lib/rustlib/src/rust/library/Cargo.toml"
        test_data = test_data + ["//bazel:rust-analyzer", "@rust_src//:library", src_manifest]
        run_env["TDDY_TOOLCHAIN_RUST_ANALYZER"] = "$(rlocationpath //bazel:rust-analyzer)"
        run_env["TDDY_TOOLCHAIN_RUST_SRC"] = "$(rlocationpath %s)" % src_manifest

    # The tests run against the stub git, never the host's: TDDY_GIT_BIN names it (tddy-git-exec).
    if git_stub:
        test_data = test_data + [_GIT_STUB]
        run_env["TDDY_GIT_BIN"] = "../$(rlocationpath %s)" % _GIT_STUB

    common = dict(
        edition = edition,
        version = _VERSION,
        crate_features = crate_features,
        compile_data = compile_data,
        rustc_env = rustc_env,
    )

    if lib:
        rust_library(
            name = name,
            crate_name = crate_name,
            srcs = srcs,
            crate_root = "src/lib.rs",
            deps = normal_deps,
            proc_macro_deps = normal_proc_macros,
            visibility = visibility,
            testonly = testonly,
            **common
        )
        unit_test_args = []
        for skip in unit_test_skips + nonhermetic_unit_tests:
            unit_test_args += ["--skip", skip]
        if unit_tests:
            rust_test(
                name = name + "-unit",
                tags = e2e_tags,
                crate = ":" + name,
                deps = test_deps + api_dep,
                proc_macro_deps = test_proc_macros,
                data = package_files + test_data + bin_data,
                args = unit_test_args,
                env = run_env,
                edition = edition,
                version = _VERSION,
                crate_features = crate_features,
                rustc_env = test_env,
                testonly = True,
                compile_data = link_files,
                rustc_flags = link_flags,
            )
            if nonhermetic_unit_tests:
                rust_test(
                    name = "nonhermetic-" + name + "-unit",
                    crate = ":" + name,
                    deps = test_deps + api_dep,
                    proc_macro_deps = test_proc_macros,
                    data = package_files + test_data + bin_data,
                    args = ["--exact"] + nonhermetic_unit_tests,
                    env = run_env,
                    edition = edition,
                    version = _VERSION,
                    crate_features = crate_features,
                    rustc_env = test_env,
                    tags = [
                        "external",
                        "no-sandbox",
                        "nonhermetic",
                        nonhermetic_tag,
                    ] + e2e_tags,
                    timeout = "long",
                    testonly = True,
                    compile_data = link_files,
                    rustc_flags = link_flags,
                )
        elif nonhermetic_unit_tests:
            fail("nonhermetic_unit_tests requires unit_tests = True")
        lib_deps = [":" + name]
    else:
        if nonhermetic_unit_tests:
            fail("nonhermetic_unit_tests requires lib = True")
        # A package with neither a library nor a binary (`tddy-integration-tests`) is tests only: its
        # `tests/*.rs` get the package's normal dependencies and its dev-dependencies together.
        if len(bins) > 1:
            fail("a bin-only package (lib = False) takes at most one entry in bins")
        lib_deps = []

    for bin_name, bin_src in bins.items():
        rust_binary(
            name = name if not lib else "bin-" + bin_name,
            crate_name = bin_name.replace("-", "_"),
            srcs = srcs,
            crate_root = bin_src,
            deps = lib_deps + normal_deps,
            proc_macro_deps = normal_proc_macros,
            visibility = visibility,
            testonly = testonly or bin_name in testonly_bins,
            rustc_flags = link_flags,
            **dict(common, compile_data = compile_data + link_files)
        )
        if bin_name in bin_unit_tests:
            rust_test(
                name = "bin-" + bin_name + "-unit",
                tags = e2e_tags,
                crate = ":" + (name if not lib else "bin-" + bin_name),
                deps = test_deps,
                proc_macro_deps = test_proc_macros,
                data = package_files + test_data + bin_data,
                env = run_env,
                edition = edition,
                version = _VERSION,
                crate_features = crate_features,
                rustc_env = test_env,
                testonly = True,
                compile_data = link_files,
                rustc_flags = link_flags,
            )

    # Cargo builds an example against the library with the dev-dependencies too, so it is `testonly` like a test.
    if examples and not lib:
        fail("examples need lib = True")
    for example_name, example_src in examples.items():
        rust_binary(
            name = "example-" + example_name,
            crate_name = example_name.replace("-", "_"),
            srcs = [example_src],
            crate_root = example_src,
            deps = lib_deps + normal_deps + test_deps,
            proc_macro_deps = normal_proc_macros + test_proc_macros,
            edition = edition,
            version = _VERSION,
            crate_features = crate_features,
            compile_data = _without(package_files, [example_src]) + lib_compile_data + link_files,
            rustc_env = rustc_env,
            testonly = True,
            rustc_flags = link_flags,
            visibility = visibility,
        )

    # A dict names each file's own capability (or capabilities); a list gives every file `nonhermetic_tag`.
    if type(nonhermetic_tests) != "dict":
        nonhermetic_tests = {test_src: nonhermetic_tag for test_src in nonhermetic_tests}

    # `tests/fixtures/` holds data a test reads, not modules of it: left out of the sources, which the
    # lint format-checks one by one (cargo fmt follows `mod` declarations only). A fixture a test does
    # compile is still there for rustc, in `compile_data`.
    support_srcs = native.glob(["tests/*/**/*.rs"], exclude = ["tests/fixtures/**"], allow_empty = True)
    integration_tests = native.glob(["tests/*.rs"], allow_empty = True)
    for test_src in per_test_data:
        if test_src not in integration_tests:
            fail("per_test_data names %s, which is not a tests/*.rs file of %s" % (test_src, native.package_name()))
    for test_src in per_test_attrs:
        if test_src not in integration_tests:
            fail("per_test_attrs names %s, which is not a tests/*.rs file of %s" % (test_src, native.package_name()))

    for test_src in integration_tests:
        if test_src in excluded_tests or test_src in nonhermetic_tests:
            continue
        stem = test_src[len("tests/"):-len(".rs")]
        test_srcs = [test_src] + support_srcs
        extra_data = per_test_data.get(test_src, [])
        rust_test(
            name = "test-" + stem,
            crate_name = stem.replace("-", "_"),
            srcs = test_srcs,
            crate_root = test_src,
            deps = lib_deps + normal_deps + test_deps,
            proc_macro_deps = normal_proc_macros + test_proc_macros,
            data = package_files + test_data + extra_data + bin_data,
            env = run_env,
            edition = edition,
            version = _VERSION,
            # cargo builds a package's integration tests with the package's features on.
            crate_features = crate_features,
            compile_data = _without(package_files, test_srcs) + test_compile_data + link_files,
            rustc_env = test_env,
            testonly = True,
            rustc_flags = link_flags,
            **_with_tags(per_test_attrs.get(test_src, {}), e2e_tags)
        )

    for excluded in excluded_tests:
        if excluded not in integration_tests:
            fail("excluded_tests names %s, which is not a tests/*.rs file of %s" % (excluded, native.package_name()))

    # Non-hermetic tests apart from the hermetic set: their own targets, tagged `external` so Bazel
    # never caches a result (the host capability is an input no action key sees), `no-sandbox` so
    # host tools, root-owned `/` or delegated cgroup v2 remain reachable, and the file's capability so
    # `--config=<capability>` selects that set.
    for test_src, capability in nonhermetic_tests.items():
        if test_src not in integration_tests:
            fail("nonhermetic_tests names %s, which is not a tests/*.rs file of %s" % (test_src, native.package_name()))
        stem = test_src[len("tests/"):-len(".rs")]
        test_srcs = [test_src] + support_srcs
        extra_data = per_test_data.get(test_src, [])
        rust_test(
            name = "nonhermetic-test-" + stem,
            crate_name = stem.replace("-", "_"),
            srcs = test_srcs,
            crate_root = test_src,
            deps = lib_deps + normal_deps + test_deps,
            proc_macro_deps = normal_proc_macros + test_proc_macros,
            data = package_files + test_data + extra_data + bin_data,
            env = run_env,
            edition = edition,
            version = _VERSION,
            crate_features = crate_features,
            compile_data = _without(package_files, test_srcs) + test_compile_data + link_files,
            rustc_env = test_env,
            tags = [
                "external",
                "no-sandbox",
                "nonhermetic",
            ] + (capability if type(capability) == "list" else [capability]) + e2e_tags,
            timeout = "long",
            testonly = True,
            rustc_flags = link_flags,
        )
