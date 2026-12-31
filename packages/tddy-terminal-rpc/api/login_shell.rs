//! The port answering which shell a login terminal runs.

/// Which shell a login terminal of an OS user runs.
pub trait LoginShells: Send + Sync {
    fn login_shell_for(&self, os_user: &str) -> String;
}
