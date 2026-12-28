//! Reading and writing `changeset.yaml`.
//!
//! Every write is atomic: a half-written manifest is unreadable to every later goal in the
//! session, and no call site wants the truncating variant.
//!
//! The functions are the `:api`'s store (`tddy_changeset_api::api::store`) — the reads and
//! writes through the filesystem port are the store's surface, which the four deep callers name
//! through the interface. This module re-exports them at the old path and keeps their tests.

pub use tddy_changeset_api::api::store::{
    ensure_changeset_recipe_on, read_changeset_on, write_changeset_atomic_on, write_changeset_on,
};

#[cfg(test)]
mod ensure_changeset_recipe_tests {
    use super::*;
    use crate::changeset::Changeset;
    use tempfile::tempdir;

    #[test]
    fn creates_a_changeset_with_the_recipe_when_none_exists_yet() {
        // Given — a session directory with no changeset.yaml at all (the daemon has allocated
        // the directory but the workflow hasn't written anything into it yet).
        let dir = tempdir().expect("tempdir");

        // When
        ensure_changeset_recipe_on(&tddy_fs_testing::DiskFs, dir.path(), "plan-pr-stack")
            .expect("ensure_changeset_recipe");

        // Then
        let cs = read_changeset_on(&tddy_fs_testing::DiskFs, dir.path())
            .expect("changeset.yaml must now exist");
        assert_eq!(cs.recipe, Some("plan-pr-stack".to_string()));
    }

    #[test]
    fn fills_in_the_recipe_on_an_existing_changeset_that_has_none_without_losing_other_fields() {
        // Given — a changeset already on disk (e.g. written by the daemon's session-metadata
        // step) that has no recipe set, but does carry other real data.
        let dir = tempdir().expect("tempdir");
        write_changeset_on(
            &tddy_fs_testing::DiskFs,
            dir.path(),
            &Changeset {
                initial_prompt: Some("plan a 3-PR todo app stack".to_string()),
                recipe: None,
                ..Changeset::default()
            },
        )
        .expect("write_changeset");

        // When
        ensure_changeset_recipe_on(&tddy_fs_testing::DiskFs, dir.path(), "plan-pr-stack")
            .expect("ensure_changeset_recipe");

        // Then
        let cs = read_changeset_on(&tddy_fs_testing::DiskFs, dir.path()).expect("read_changeset");
        assert_eq!(cs.recipe, Some("plan-pr-stack".to_string()));
        assert_eq!(
            cs.initial_prompt,
            Some("plan a 3-PR todo app stack".to_string()),
            "existing fields must survive filling in the recipe"
        );
    }

    #[test]
    fn does_not_overwrite_an_already_set_different_recipe() {
        // Given — a resumed session whose changeset already has a (different) recipe recorded.
        let dir = tempdir().expect("tempdir");
        write_changeset_on(
            &tddy_fs_testing::DiskFs,
            dir.path(),
            &Changeset {
                recipe: Some("tdd".to_string()),
                ..Changeset::default()
            },
        )
        .expect("write_changeset");

        // When
        ensure_changeset_recipe_on(&tddy_fs_testing::DiskFs, dir.path(), "plan-pr-stack")
            .expect("ensure_changeset_recipe");

        // Then — the existing recipe is left untouched, not clobbered by the new call.
        let cs = read_changeset_on(&tddy_fs_testing::DiskFs, dir.path()).expect("read_changeset");
        assert_eq!(cs.recipe, Some("tdd".to_string()));
    }
}
