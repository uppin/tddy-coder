//! Validate `generated/{recipe}/` schemas and protos referenced in `goals.json`,
//! write `schema-manifest.json`, and emit `generated/proto_basenames.rs` and
//! `generated/goal_registry.rs`
//! (single source of truth for CLI goal name ↔ schema file ↔ proto file).
//!
//! The generator is `build/generate.rs`, a function that writes into a directory it is given; this
//! script runs it over the package's own `generated/`. Bazel does not run this script (it cannot write
//! into the source tree): `tests/generated_files_are_current.rs` runs the same function into a
//! temporary directory and compares it with the committed files.

use std::io;
use std::path::PathBuf;

#[path = "build/generate.rs"]
mod generate;

fn main() -> io::Result<()> {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let generated = manifest_dir.join("generated");

    println!(
        "cargo:rerun-if-changed={}",
        manifest_dir.join("goals.json").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        manifest_dir.join("build.rs").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        manifest_dir.join("build").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        manifest_dir.join("proto").display()
    );
    println!("cargo:rerun-if-changed={}", generated.join("tdd").display());

    let written = generate::generate_into(&manifest_dir, &generated)?;

    println!(
        "tddy-workflow-recipes: wrote {}; validated schemas in {}",
        written
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", "),
        generated.join("tdd").display()
    );

    Ok(())
}
