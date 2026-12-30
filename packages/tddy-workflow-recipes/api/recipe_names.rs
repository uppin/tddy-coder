//! The recipe names a `--recipe`, a recipe YAML or `StartSession.recipe` may carry.

/// Every supported recipe name, in the order an unknown-recipe error lists them.
pub const SUPPORTED_RECIPE_NAMES: &[&str] = &[
    "tdd",
    "bugfix",
    "free-prompting",
    "grill-me",
    "tdd-small",
    "review",
    "merge-pr",
];
