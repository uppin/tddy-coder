use std::path::Path;

/// The branch a session is being spawned on: the repository, the work item, and the new branch's name.
#[derive(Debug, Clone, Copy)]
pub struct SpawnedBranch<'a> {
    pub repo_root: &'a Path,
    pub work_item_id: &'a str,
    pub new_branch_name: &'a str,
}
