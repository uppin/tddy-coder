/// The local branch name behind a `<remote>/<branch>` reference: strips one leading
/// `<remote>/` when present, and leaves any other name (already local, or carrying a different
/// remote prefix) unchanged.
///
/// Exactly one leading `<remote>/` is stripped: a repository may legitimately hold a local branch
/// whose name starts with `<remote>/`, and stripping repeatedly would rename it.
#[must_use]
pub fn local_branch_name_for_remote<'a>(reference: &'a str, remote: &str) -> &'a str {
    let reference = reference.trim();
    let prefix = format!("{remote}/");
    reference.strip_prefix(&prefix).unwrap_or(reference)
}
