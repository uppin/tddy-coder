//! Acceptance test for the `dev` set of `bazel/binaries.tsv` — the one list of binaries a running
//! dev stack can invoke, staged by `web-dev --build` and `desktop-dev --build` through
//! `scripts/bazel-bins.sh`.

use std::path::PathBuf;

use tddy_e2e_scripts::dev_script_contract::{
    read_repo_file, verify_dev_set_covers_installed_siblings, verify_syntax, BINARIES_TABLE,
    STAGING_SCRIPT,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
}

/// `bash -n` must accept the staging script — a syntax error there kills the launcher rather than
/// the build.
#[test]
fn the_staging_script_bash_syntax_is_valid() {
    // Given
    let path = repo_root().join(STAGING_SCRIPT);

    // When / Then
    verify_syntax(&path);
}

/// Every binary `install` ships beside the daemon must be in the `dev` set: the resolvers in the
/// running stack look for those names next to `current_exe()`, and a dev run resolves the same way
/// against `target/debug`.
#[test]
fn the_dev_set_covers_every_installed_sibling() {
    // Given
    let root = repo_root();
    let table = read_repo_file(&root, BINARIES_TABLE);
    let install = read_repo_file(&root, "install");

    // When / Then
    verify_dev_set_covers_installed_siblings(&table, &install);
}
