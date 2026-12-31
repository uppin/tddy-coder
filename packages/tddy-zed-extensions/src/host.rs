//! The languages a host routes: the built-in Rust support, then every installed extension's.
//!
//! The one place both the index daemon's binary and `tddy-daemon` build their registry, so the
//! index daemon and the session level — which worktrees are served, the warm-up, the executor's
//! availability — agree on which worktrees have an index. A copy in either program could drift from
//! the other.

use std::sync::Arc;

use tddy_code_restructuring::backends::rust::RustSupport;
use tddy_code_restructuring::SupportRegistry;
use tddy_fs_contract::Fs;

use crate::dir::ExtensionsDir;
use crate::support::{ExtensionSupport, InstalledExtensions};

/// [`host_supports_launching`] with the built-in Rust support launching `rust-analyzer` from `PATH`.
pub fn host_supports(fs: Arc<dyn Fs>) -> anyhow::Result<SupportRegistry> {
    let rust = RustSupport::new(Arc::clone(&fs));
    host_supports_launching(fs, rust)
}

/// The languages a host routes: `rust` as the built-in, then every Zed extension installed under
/// `<tddy data dir>/extensions` (`TDDY_DATA_DIR`, else `$HOME/.tddy`), each grammar that does not
/// load logged once, by name, and leaving the other languages working (`#reshape`
/// extension-outline, R8; extension-language-server, R7). Its [`SupportRegistry::allow_list`] is
/// what the language-server registry is built from.
pub fn host_supports_launching(
    fs: Arc<dyn Fs>,
    rust: RustSupport,
) -> anyhow::Result<SupportRegistry> {
    host_languages_launching(fs, rust).map(|host| host.supports)
}

/// The languages a host routes, and the installed extension languages among them that `verify`
/// judges beyond Rust.
pub struct HostLanguages {
    /// The built-in Rust support, then every installed extension's languages.
    pub supports: SupportRegistry,
    /// The installed extension languages, sharing `supports`' grammar store.
    pub extensions: Vec<ExtensionSupport>,
}

/// [`host_supports_launching`], and the installed extension languages themselves beside the
/// registry that holds them: what a host verifies the changed files of, as
/// [`crate::VerifiedExtensions`] (`#reshape` extension-code-actions, R5). Loaded once, so the
/// registry and the verifies share one grammar store.
pub fn host_languages_launching(
    fs: Arc<dyn Fs>,
    rust: RustSupport,
) -> anyhow::Result<HostLanguages> {
    let mut supports = SupportRegistry::with_builtin_rust(rust);
    let loaded = supports.register_installed(fs, &ExtensionsDir::resolve()?)?;
    for failure in &loaded.failures {
        log::error!(target: "tddy_index_daemon::supports", "{failure}");
    }
    Ok(HostLanguages {
        supports,
        extensions: loaded.supports,
    })
}
