//! The Rust toolchain a Bazel test runs `cargo`, `rustc` and `rustfmt` from (`#bazel-rust-2` 21/21).
//!
//! Code under test that spawns `cargo` or `rustfmt` by name (the restructure engine's compile gate and
//! tidy) finds them on `PATH`, and a Bazel test's `PATH` has none. `tddy_rust_crate(test_toolchain = True)`
//! hands the toolchain's own tools to the tests as data and names them in [`CARGO_ENV`], [`CARGO_CLIPPY_ENV`],
//! [`RUSTC_ENV`], [`RUSTDOC_ENV`] and [`RUSTFMT_ENV`] by runfiles path (`$(rlocationpath …)`); [`toolchain_on_path`] resolves those against
//! `TEST_SRCDIR`, the absolute runfiles root, and makes their directories absolute (the
//! engine spawns with its working directory on a temporary workspace, where a relative `PATH` entry no longer
//! resolves) and puts them first on `PATH`. The tools do not share a directory: `cargo` is in `<tools>/bin`,
//! `rustc` and the std sysroot it finds relative to itself are in `<tools>/rust_toolchain`, and `rustfmt` is
//! a nightly in a repository of its own, whose `bin` also holds a nightly `rustc` — it goes last on `PATH`, and
//! `RUSTC` names the stable one for cargo. Under cargo the variables are unset and nothing happens.
//!
//! `tddy_rust_crate(test_rust_analyzer = True)` adds the tests' language server: the pinned release's
//! `rust-analyzer` in [`RUST_ANALYZER_ENV`], which goes on `PATH` after the toolchain's own, and its
//! `rust-src` in [`RUST_SRC_ENV`]. The toolchain's sysroot carries no standard-library sources, so
//! `RUST_SRC_PATH` names them for rust-analyzer. The proc-macro server needs nothing: it is part of the
//! sysroot's own `libexec`. rust-analyzer runs `cargo metadata` over those sources, which needs the
//! crates the standard library depends on: they come with `rust-src` as a directory source (`vendor/`,
//! beside `library/`), and the test's cargo home points cargo at it and takes it off the network.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::Once;

/// The toolchain's `cargo`, by runfiles path.
pub const CARGO_ENV: &str = "TDDY_TOOLCHAIN_CARGO";
/// The toolchain's `rustc`, by runfiles path.
pub const RUSTC_ENV: &str = "TDDY_TOOLCHAIN_RUSTC";
/// The toolchain's `cargo-clippy` (which finds `clippy-driver` beside itself), by runfiles path.
pub const CARGO_CLIPPY_ENV: &str = "TDDY_TOOLCHAIN_CARGO_CLIPPY";
/// The toolchain's `rustdoc`, by runfiles path.
pub const RUSTDOC_ENV: &str = "TDDY_TOOLCHAIN_RUSTDOC";
/// Every file of the toolchain's `rustfmt` target, space-separated runfiles paths.
pub const RUSTFMT_ENV: &str = "TDDY_TOOLCHAIN_RUSTFMT";
/// The pinned `rust-analyzer`, by runfiles path; set only for `tddy_rust_crate(test_rust_analyzer = True)`.
pub const RUST_ANALYZER_ENV: &str = "TDDY_TOOLCHAIN_RUST_ANALYZER";
/// The `Cargo.toml` of the standard library's sources (`rust-src`), by runfiles path; set with
/// [`RUST_ANALYZER_ENV`].
pub const RUST_SRC_ENV: &str = "TDDY_TOOLCHAIN_RUST_SRC";

/// `path` made absolute against `runfiles` (a runfiles path is relative to the runfiles root).
pub fn absolute(path: &Path, runfiles: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        runfiles.join(path)
    }
}

/// The entry of a space-separated list of files whose file name is `name`.
pub fn file_named<'a>(files: &'a str, name: &str) -> Option<&'a Path> {
    files
        .split_whitespace()
        .map(Path::new)
        .find(|file| file.file_name() == Some(OsStr::new(name)))
}

/// The directories of `tools`, each first among the entries of `path`, in the order given.
pub fn with_dirs_first(tools: &[PathBuf], path: Option<&OsStr>) -> OsString {
    let rest = path.map(std::env::split_paths).into_iter().flatten();
    let dirs = tools.iter().map(|tool| {
        tool.parent()
            .expect("a tool is a file in a directory")
            .to_path_buf()
    });
    std::env::join_paths(dirs.chain(rest)).expect("a toolchain directory has no `:` in it")
}

/// The `rust-analyzer` a test drives: `named` resolved against `runfiles`, or none when nobody named one.
/// [`toolchain_on_path`] puts its directory on `PATH` after the toolchain's own.
pub fn rust_analyzer(named: Option<&OsStr>, runfiles: &Path) -> Option<PathBuf> {
    named.map(|named| absolute(Path::new(named), runfiles))
}

fn from_env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| {
        panic!("{name} is not set: `tddy_rust_crate(test_toolchain = True)` sets all of the toolchain's variables")
    })
}

fn tool(path: &Path, runfiles: &Path, what: &str) -> PathBuf {
    let tool = absolute(path, runfiles);
    assert!(
        tool.is_file(),
        "the toolchain's {what} is not at {}: `test_toolchain = True` puts it in the test's data",
        tool.display()
    );
    tool
}

/// The cargo configuration that resolves crates.io from the directory source at `vendor`, offline.
pub fn offline_from(vendor: &Path) -> String {
    format!(
        "[source.crates-io]\nreplace-with = \"std-deps\"\n\n[source.std-deps]\ndirectory = {:?}\n\n\
         [net]\noffline = true\n",
        vendor.display().to_string()
    )
}

/// Makes `home` the test's cargo home, resolving the standard library's dependencies from the directory
/// source beside `library`, the sources' workspace.
fn a_cargo_home_over_the_std_dependencies(home: &Path, library: &Path) {
    let vendor = library.with_file_name("vendor");
    assert!(
        vendor.is_dir(),
        "the standard library's dependencies are not at {}: `test_rust_analyzer = True` puts them in the test's data",
        vendor.display()
    );
    std::fs::create_dir_all(home).expect("the test's cargo home is created");
    std::fs::write(home.join("config.toml"), offline_from(&vendor))
        .expect("the test's cargo configuration is written");
    std::env::set_var("CARGO_HOME", home);
}

/// Puts the Bazel-provided toolchain first on `PATH`, once, names its `rustc` for cargo and gives cargo a
/// home under the test's temporary directory (it writes there even for a workspace without dependencies).
/// A test that names a `rust-analyzer` gets it on `PATH` too, with `RUST_SRC_PATH` naming the standard
/// library's sources.
/// A no-op when [`CARGO_ENV`] is unset, which is every cargo run.
pub fn toolchain_on_path() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let Some(cargo) = std::env::var_os(CARGO_ENV) else {
            return;
        };
        let runfiles = PathBuf::from(from_env("TEST_SRCDIR"));
        let cargo = tool(Path::new(&cargo), &runfiles, "cargo");
        let rustc = tool(Path::new(&from_env(RUSTC_ENV)), &runfiles, "rustc");
        let clippy = tool(
            Path::new(&from_env(CARGO_CLIPPY_ENV)),
            &runfiles,
            "cargo-clippy",
        );
        let rustdoc = tool(Path::new(&from_env(RUSTDOC_ENV)), &runfiles, "rustdoc");
        let rustfmt_files = from_env(RUSTFMT_ENV);
        let rustfmt = file_named(&rustfmt_files, "rustfmt")
            .unwrap_or_else(|| panic!("{RUSTFMT_ENV} lists no rustfmt: {rustfmt_files}"));
        let rustfmt = tool(rustfmt, &runfiles, "rustfmt");
        let analyzer = rust_analyzer(std::env::var_os(RUST_ANALYZER_ENV).as_deref(), &runfiles)
            .map(|analyzer| tool(&analyzer, &runfiles, "rust-analyzer"));

        let mut tools = vec![cargo, clippy, rustc.clone(), rustdoc.clone(), rustfmt];
        if let Some(analyzer) = analyzer {
            let manifest = tool(Path::new(&from_env(RUST_SRC_ENV)), &runfiles, "rust-src");
            let library = manifest
                .parent()
                .expect("a manifest is a file in a directory");
            std::env::set_var("RUST_SRC_PATH", library);
            let home = Path::new(&from_env("TEST_TMPDIR")).join("cargo-home");
            a_cargo_home_over_the_std_dependencies(&home, library);
            tools.push(analyzer);
        }

        let path = with_dirs_first(&tools, std::env::var_os("PATH").as_deref());
        std::env::set_var("PATH", path);
        std::env::set_var("RUSTC", &rustc);
        // The nightly repository `rustfmt` comes from has a `rustdoc` of its own on `PATH` too.
        std::env::set_var("RUSTDOC", &rustdoc);
        if std::env::var_os("CARGO_HOME").is_none() {
            if let Some(tmp) = std::env::var_os("TEST_TMPDIR") {
                std::env::set_var("CARGO_HOME", Path::new(&tmp).join("cargo-home"));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_runfiles_path_resolves_against_the_runfiles_root() {
        // Given Bazel's value: a runfiles path, repository first
        let cargo = Path::new("rules_rust++rust+tools/bin/cargo");

        // When it is made absolute
        let cargo = absolute(cargo, Path::new("/run/test.runfiles"));

        // Then it is under the runfiles root
        assert_eq!(
            cargo,
            Path::new("/run/test.runfiles/rules_rust++rust+tools/bin/cargo")
        );
    }

    #[test]
    fn an_absolute_tool_is_left_alone() {
        let tool = absolute(Path::new("/nix/store/x/bin/cargo"), Path::new("/ignored"));
        assert_eq!(tool, Path::new("/nix/store/x/bin/cargo"));
    }

    #[test]
    fn the_rustfmt_is_picked_out_of_the_files_of_its_target() {
        let files = "../fmt/bin/rustc ../fmt/bin/rustfmt ../fmt/lib/libLLVM.dylib";
        assert_eq!(
            file_named(files, "rustfmt"),
            Some(Path::new("../fmt/bin/rustfmt"))
        );
        assert_eq!(file_named(files, "cargo"), None);
    }

    #[test]
    fn each_tools_directory_comes_first_in_the_order_given() {
        let path = with_dirs_first(
            &[
                PathBuf::from("/t/bin/cargo"),
                PathBuf::from("/t/rust_toolchain/bin/rustc"),
                PathBuf::from("/f/bin/rustfmt"),
            ],
            Some(OsStr::new("/usr/bin:/bin")),
        );
        assert_eq!(
            path,
            OsString::from("/t/bin:/t/rust_toolchain/bin:/f/bin:/usr/bin:/bin")
        );
    }

    #[test]
    fn a_named_rust_analyzer_is_found_under_the_runfiles_root() {
        // Given Bazel's value: a runfiles path, repository first
        let named = OsStr::new("rust_analyzer_x86_64-unknown-linux-gnu/bin/rust-analyzer");

        // When it is resolved
        let analyzer = rust_analyzer(Some(named), Path::new("/run/test.runfiles"));

        // Then it is the file under the runfiles root
        assert_eq!(
            analyzer,
            Some(PathBuf::from(
                "/run/test.runfiles/rust_analyzer_x86_64-unknown-linux-gnu/bin/rust-analyzer"
            ))
        );
    }

    #[test]
    fn a_test_that_names_no_rust_analyzer_gets_none() {
        assert_eq!(rust_analyzer(None, Path::new("/run/test.runfiles")), None);
    }

    #[test]
    fn cargo_resolves_crates_io_from_the_directory_source_and_stays_offline() {
        // Given the directory of the standard library's dependencies
        let vendor = Path::new("/run/test.runfiles/rust_src/vendor");

        // When the test's cargo configuration is written for it
        let config = offline_from(vendor);

        // Then crates.io is replaced by that directory, and cargo has no network
        assert_eq!(
            config,
            "[source.crates-io]\nreplace-with = \"std-deps\"\n\n[source.std-deps]\n\
             directory = \"/run/test.runfiles/rust_src/vendor\"\n\n[net]\noffline = true\n"
        );
    }

    #[test]
    fn a_missing_path_leaves_only_the_toolchain_directories() {
        let path = with_dirs_first(&[PathBuf::from("/t/bin/cargo")], None);
        assert_eq!(path, OsString::from("/t/bin"));
    }
}
