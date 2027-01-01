//! The refusals of `repoint_facade_imports` that need the code: an undeclared defining crate, a
//! rename in a body, a path spelled across whitespace or a comment, a duplicate binding, an
//! attribute above a group that must split, and an anchor that names no module.
//!
//! Every one names what made it refuse — the path, the file and the line where it is written — so a
//! reader can find the line rather than only learn that the operation declined.
//!
//! The first six are sentences rather than errors: a path through this crate's own facade is refused
//! with one ([`refused`]), and a path through another crate's is left as written and noted with it.

use crate::RestructureError;

fn malformed(reason: impl Into<String>) -> RestructureError {
    RestructureError::MalformedPlan(reason.into())
}

/// The refusal that says `reason`.
pub(super) fn refused(reason: String) -> RestructureError {
    malformed(reason)
}

/// A range anchor that covers no `mod` declaration names no module to re-point.
pub(super) fn no_module_in(file: &str, line: u32) -> RestructureError {
    malformed(format!(
        "{file}:{line}: this range covers no `mod` declaration, so it names no module to re-point \
         — anchor the operation on a module's `mod` declaration, or on the file itself"
    ))
}

/// The defining crate is one the package does not declare, and adding a dependency is
/// the cross-crate moves' pass rather than this one's.
pub(super) fn undeclared_crate(file: &str, line: u32, path: &str, krate: &str) -> String {
    format!(
        "{file}:{line}: `{path}` is defined in `{krate}`, which neither this package's `Cargo.toml` \
         nor its `BUILD.bazel` declares — add the dependency, or leave the path as it is"
    )
}

/// The defining crate is one the manifest declares and the package's build file leaves out, so Bazel
/// would not find it.
pub(super) fn unlisted_crate(file: &str, line: u32, path: &str, krate: &str) -> String {
    format!(
        "{file}:{line}: `{path}` is defined in `{krate}`, which this package's `Cargo.toml` declares \
         and its `BUILD.bazel` does not list — add its label there, or leave the path as it is"
    )
}

/// The defining crate is one another package that compiles the file, by `#[path]`, does not have.
pub(super) fn missing_in_a_sharer(
    file: &str,
    line: u32,
    path: &str,
    krate: &str,
    package: &str,
) -> String {
    format!(
        "{file}:{line}: `{path}` is defined in `{krate}`, which the package `{package}` does not \
         declare, and it compiles this file too — add the dependency there, or leave the path as it is"
    )
}

/// A path spelled across whitespace or with a comment inside it cannot be addressed by a byte
/// replacement, so it is refused rather than guessed at.
pub(super) fn spelled_across(file: &str, line: u32, path: &str) -> String {
    format!(
        "{file}:{line}: `{path}` is spelled across whitespace or a comment, which the path rewrite \
         cannot address — write it on one line"
    )
}

/// A facade that renames its item cannot be followed in a body: the token that changes would be
/// neither a re-point a reader expects nor one `verify` excuses.
pub(super) fn renamed_in_a_body(file: &str, line: u32, path: &str) -> String {
    format!(
        "{file}:{line}: `{path}` is renamed by the facade it goes through, and a path in a body \
         cannot be renamed — name it where it is defined, or import it under a `use`"
    )
}

/// Re-pointing a `use` onto a path whose name is already bound in the same scope would be `E0252`.
pub(super) fn binds_a_name_twice(file: &str, line: u32, path: &str, other: &str) -> String {
    format!(
        "{file}:{line}: re-pointing `{path}` would bind a name the same scope already binds \
         through `{other}`, which is `E0252` — remove one of the two"
    )
}
