//! The repositories a daemon knows, their hosts, and their branches: the registry of
//! `projects.yaml` over the filesystem port it is handed, and the rules of a project row.
//!
//! Extracted from `tddy-daemon` by `#unbundle` node 9. `project.ProjectService`, family D, is
//! served by `tddy-daemon-rpc`.

pub mod project_provision;
pub mod project_storage;

#[cfg(test)]
mod tests {
    use super::*;

    /// An unreadable store is an error, never an empty answer.
    #[test]
    fn refuses_to_read_a_store_it_cannot_parse() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("projects.yaml"), "\x00\x01not yaml").unwrap();
        let outcome = project_storage::read_projects_on(&tddy_fs_testing::DiskFs, dir.path());
        assert!(outcome.is_err());
    }

    #[test]
    fn reads_no_projects_from_a_directory_that_has_none() {
        let dir = tempfile::tempdir().unwrap();
        let projects =
            project_storage::read_projects_on(&tddy_fs_testing::DiskFs, dir.path()).unwrap();
        assert!(projects.is_empty());
    }
}
