//! `tddy-workspace-bins` cannot depend on this crate, so it spells the variable out; the two
//! spellings must name the same one.

#[test]
fn the_stubs_variable_is_the_one_tddy_git_exec_reads() {
    // Then
    assert_eq!(
        tddy_workspace_bins::git_stub::GIT_BIN_ENV,
        tddy_git_exec::GIT_BIN_ENV
    );
}
