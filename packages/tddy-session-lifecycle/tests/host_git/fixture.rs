// The git these suites' hosts are given, `include!`d by each fixture module that builds a host (an
// included file, not a module, so one suite may include two fixtures that each build one). A
// tests-only wiring part turns `real-git` on and its hosts run `tddy-git`, as the daemon does; this
// crate's own suites may not name it, so theirs run the testing crate's `git` over their own
// repositories.

#[cfg(feature = "real-git")]
fn suite_host_git() -> std::sync::Arc<dyn tddy_git_api::api::HostGit> {
    std::sync::Arc::new(tddy_git::GitCli)
}

#[cfg(not(feature = "real-git"))]
fn suite_host_git() -> std::sync::Arc<dyn tddy_git_api::api::HostGit> {
    tddy_git_testing::repo_git()
}
