//! The committed `generated/` files are what `goals.json` generates.
//!
//! `build.rs` rewrites them under cargo. Bazel never runs it, so this is what tells a change to
//! `goals.json` (or to the generator) that did not regenerate them: the same generator writes into a
//! temporary directory and the result is compared, byte for byte, with the committed files.

use std::fs;
use std::path::{Path, PathBuf};

#[path = "../build/generate.rs"]
mod generate;

fn package_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// A fresh temporary directory the generator wrote into; it is removed with the value.
struct Regenerated(tempfile::TempDir);

impl Regenerated {
    fn from_goals_json() -> Self {
        let out = tempfile::tempdir().expect("a temporary directory");
        generate::generate_into(package_dir(), out.path()).expect("the generator runs");
        Self(out)
    }

    fn file(&self, name: &str) -> String {
        fs::read_to_string(self.0.path().join(name))
            .unwrap_or_else(|e| panic!("the generator wrote {name}: {e}"))
    }
}

fn committed(name: &str) -> String {
    let path: PathBuf = package_dir().join("generated").join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{} is committed: {e}", path.display()))
}

fn assert_current(name: &str) {
    // Given the files the generator writes from `goals.json`
    let regenerated = Regenerated::from_goals_json();

    // Then the committed file is the same, so `build.rs` would change nothing
    assert_eq!(
        committed(name),
        regenerated.file(name),
        "generated/{name} is out of date: regenerate it from `goals.json` \
         (`build/generate.rs`) and commit it"
    );
}

#[test]
fn the_committed_schema_manifest_is_what_goals_json_generates() {
    assert_current("schema-manifest.json");
}

#[test]
fn the_committed_proto_basenames_are_what_goals_json_generates() {
    assert_current("proto_basenames.rs");
}

#[test]
fn the_committed_goal_registry_is_what_goals_json_generates() {
    assert_current("goal_registry.rs");
}
