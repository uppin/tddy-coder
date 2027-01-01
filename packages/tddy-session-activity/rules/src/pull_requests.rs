//! What names a pull request's repository.

/// A repository, `owner/name`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PrRepo {
    pub owner: String,
    pub name: String,
}
