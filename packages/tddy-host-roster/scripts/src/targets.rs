//! Where launch scripts live on a target, and how a script and a repository are keyed.

/// Where launch scripts live on a target.
pub const LAUNCH_BIN_DIR: &str = "~/.tddy/bin";

/// The start script's file name on a target.
pub const START_SCRIPT_NAME: &str = "tddy-start-session";

/// The SHA-256 of `body`'s exact bytes, lowercase hex — how a cached script and the
/// copy installed on its host are compared.
pub fn launch_script_sha256(body: &str) -> String {
    use sha2::Digest as _;
    let digest = sha2::Sha256::digest(body.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The key a repository's worktree scripts are cached under: its clone URL with the
/// scheme, user and `.git` suffix removed and the rest lower-cased, so the https,
/// ssh and git spellings of one repository share one set.
pub fn repo_key_for(clone_url: &str) -> String {
    let without_scheme = match clone_url.split_once("://") {
        Some((_scheme, rest)) => rest.to_string(),
        None => clone_url.to_string(),
    };
    let without_user = match without_scheme.split_once('@') {
        Some((_user, rest)) if !rest.starts_with('/') => rest.to_string(),
        _ => without_scheme,
    };
    let host_and_path = without_user.replacen(':', "/", 1);
    let trimmed = host_and_path.trim_end_matches('/').trim_end_matches(".git");
    trimmed.to_lowercase()
}
