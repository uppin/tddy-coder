"""rust-analyzer for tests that drive it: the pinned Rust release's own component, one per host platform.

`tddy_rust_crate(test_rust_analyzer = True)` gives the tests `//bazel:rust-analyzer` (the execution
platform's `@rust_analyzer_<triple>`) and `@rust_src` as data, and names them in
`TDDY_TOOLCHAIN_RUST_ANALYZER` and `TDDY_TOOLCHAIN_RUST_SRC`. The version is the one `MODULE.bazel` pins
for rustc: rust-analyzer's proc-macro server speaks to that compiler and no other (the server itself is
`libexec/rust-analyzer-proc-macro-srv` of the toolchain's sysroot, so it cannot differ from rustc).

Each SHA-256 is the one static.rust-lang.org publishes beside the archive (`<archive>.sha256`).
Raising the toolchain version means raising this one and recomputing them.
"""

load("@bazel_tools//tools/build_defs/repo:http.bzl", "http_archive")

# The Rust release both the toolchain and rust-analyzer come from.
RUST_ANALYZER_VERSION = "1.94.1"

# Host triple → SHA-256 of static.rust-lang.org/dist/rust-analyzer-<version>-<triple>.tar.xz.
RUST_ANALYZER_SHA256 = {
    "aarch64-apple-darwin": "034383d089a2f76b49c38d77c22afe64335b5e96e3886201a9d7d6ad48f5646d",
    "aarch64-unknown-linux-gnu": "40516ad93caf593b19bdaea6b9856f18db191325c7bb311ce25224be98217794",
    "x86_64-apple-darwin": "c303bfb8a7b1b90a774a607f66b40a27df11dad9a90d36d83a3d25790ddeec62",
    "x86_64-unknown-linux-gnu": "80a12544fc80e045bb5a4a0f4339a7f0e0953d9d09b9a37cdcd7147331f0d760",
}

# SHA-256 of static.rust-lang.org/dist/rust-src-<version>.tar.xz (one archive for every platform): the
# standard library's sources, which the toolchain's sysroot does not carry.
RUST_SRC_SHA256 = "cb3756156fe6d2d6cedad327c94ad3721b612c4cd20dfb226d7543250788b66c"

_DIST = "https://static.rust-lang.org/dist/%s.tar.xz"

_ANALYZER_BUILD = """\
package(default_visibility = ["//visibility:public"])

filegroup(
    name = "rust-analyzer",
    srcs = ["bin/rust-analyzer"],
)
"""

_SRC_BUILD = """\\
package(default_visibility = ["//visibility:public"])

# `Cargo.toml` of the library workspace: the one file that names the directory holding it.
exports_files(["lib/rustlib/src/rust/library/Cargo.toml"])

filegroup(
    name = "library",
    srcs = glob([
        "lib/rustlib/src/rust/library/**",
        "lib/rustlib/src/rust/vendor/**",
    ]),
)
"""

_CRATE = "https://static.crates.io/crates/{name}/{name}-{version}.crate"

def _registry_packages(lockfile):
    """The (name, version, checksum) of every package of `lockfile` that comes from a registry."""
    packages = []
    for block in lockfile.split("[[package]]")[1:]:
        fields = {}
        for line in block.splitlines():
            key, separator, value = line.partition(" = ")
            if separator and value.startswith("\""):
                fields[key] = value.strip("\"")
        if "checksum" in fields:
            packages.append((fields["name"], fields["version"], fields["checksum"]))
    return packages

def _rust_src_impl(ctx):
    archive = "rust-src-" + RUST_ANALYZER_VERSION
    ctx.download_and_extract(
        url = _DIST % archive,
        sha256 = RUST_SRC_SHA256,
        stripPrefix = archive + "/rust-src",
    )

    # rust-analyzer loads the standard library with `cargo metadata` over its workspace, which needs the
    # manifests of the crates std depends on: cargo would fetch them from crates.io in the middle of a test.
    # They are fetched here instead, into a directory source, each by the checksum of the library's own
    # `Cargo.lock`, which the archive's SHA-256 above pins.
    packages = _registry_packages(ctx.read("lib/rustlib/src/rust/library/Cargo.lock"))
    if not packages:
        fail("the library's Cargo.lock lists no registry package: its format changed")
    # Downloaded in parallel, then unpacked: a `.crate` is a gzipped tar, which the name tells `extract`.
    downloads = []
    for name, version, checksum in packages:
        downloads.append(ctx.download(
            url = _CRATE.format(name = name, version = version),
            output = "crates/%s-%s.tar.gz" % (name, version),
            sha256 = checksum,
            block = False,
        ))
    for download in downloads:
        download.wait()
    for name, version, _ in packages:
        ctx.extract(
            archive = "crates/%s-%s.tar.gz" % (name, version),
            output = "lib/rustlib/src/rust/vendor",
        )
        ctx.delete("crates/%s-%s.tar.gz" % (name, version))
    for name, version, checksum in packages:
        ctx.file(
            "lib/rustlib/src/rust/vendor/%s-%s/.cargo-checksum.json" % (name, version),
            json.encode({"files": {}, "package": checksum}),
        )
    ctx.file("BUILD.bazel", _SRC_BUILD)

_rust_src = repository_rule(
    implementation = _rust_src_impl,
    doc = "The standard library's sources, and beside them the crates it depends on as a cargo directory source.",
)

def _rust_analyzer_impl(_module_ctx):
    for triple, sha256 in RUST_ANALYZER_SHA256.items():
        archive = "rust-analyzer-%s-%s" % (RUST_ANALYZER_VERSION, triple)
        http_archive(
            name = "rust_analyzer_" + triple,
            urls = [_DIST % archive],
            sha256 = sha256,
            strip_prefix = archive + "/rust-analyzer-preview",
            build_file_content = _ANALYZER_BUILD,
        )
    _rust_src(name = "rust_src")

def _rust_analyzer_sysroot_impl(ctx):
    # The component is built to be installed into the toolchain's own sysroot: its run path is
    # `$ORIGIN/../lib` (`@loader_path/../lib` on macOS), where it loads rustc's `librustc_driver`. That
    # layout is rebuilt here. The binary is a copy, not a symlink, because the loader resolves `$ORIGIN`
    # through symlinks.
    analyzer = ctx.actions.declare_file(ctx.label.name + "/bin/rust-analyzer")
    ctx.actions.run_shell(
        inputs = [ctx.file.analyzer],
        outputs = [analyzer],
        command = 'cp "$1" "$2"',
        arguments = [ctx.file.analyzer.path, analyzer.path],
        mnemonic = "CopyRustAnalyzer",
    )
    libraries = []
    for library in ctx.files.rustc_libs:
        # The sysroot's own `lib/`, not the target libraries under `lib/rustlib/`, which repeat some names.
        if not library.dirname.endswith("/rust_toolchain/lib"):
            continue
        link = ctx.actions.declare_file(ctx.label.name + "/lib/" + library.basename)
        ctx.actions.symlink(output = link, target_file = library)
        libraries.append(link)
    if not libraries:
        fail("no file of %s is in a `lib` directory: rust-analyzer would not load" % ctx.attr.rustc_libs.label)
    return [DefaultInfo(
        files = depset([analyzer]),
        runfiles = ctx.runfiles(files = [analyzer] + libraries),
    )]

rust_analyzer_sysroot = rule(
    implementation = _rust_analyzer_sysroot_impl,
    attrs = {
        "analyzer": attr.label(mandatory = True, allow_single_file = True),
        "rustc_libs": attr.label(mandatory = True, allow_files = True),
    },
    doc = "`rust-analyzer` beside the libraries of the rustc it was released with; its one output is the binary.",
)

rust_analyzer = module_extension(
    implementation = _rust_analyzer_impl,
    doc = "Declares rust_analyzer_<triple> for every triple of RUST_ANALYZER_SHA256, and rust_src.",
)
