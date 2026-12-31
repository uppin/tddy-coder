//! The warm index's `LspExecutor` over an installed extension's language support: availability is
//! decided by the engine's support registry, so the suite stands in a support that implements the
//! engine's `LanguageSupport`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_code_restructuring::{LanguageBackend, LanguageSupport, ServerHandle, SupportRegistry};
use tddy_index_daemon::HostIndexedWorkspaces;
use tddy_lsp::{LanguageId, LaunchSpec, LspError};
use tddy_lsp_executor::index_backed::{IndexChannel, IndexLspExecutor};
use tddy_toolcall::toolcall::lsp::LspExecutor;

/// An index nothing dials: availability is decided before any channel is asked for.
struct AnUndialledIndex;

#[async_trait::async_trait]
impl IndexChannel for AnUndialledIndex {
    async fn connect(&self) -> Result<tonic::transport::Channel, String> {
        unreachable!("availability dials nothing")
    }
}

/// An installed extension's TOML support with a configured server, standing in for one.
struct ATomlSupportWithAServer {
    id: LanguageId,
}

impl LanguageSupport for ATomlSupportWithAServer {
    fn id(&self) -> &LanguageId {
        &self.id
    }

    fn claims(&self, path: &Path) -> bool {
        path.extension()
            .is_some_and(|extension| extension == "toml")
    }

    fn launch(&self) -> Option<LaunchSpec> {
        Some(LaunchSpec::new("/opt/fake-ls"))
    }

    fn workspace_root(&self, _file: &Path, root: &Path) -> Result<PathBuf, LspError> {
        Ok(root.to_path_buf())
    }

    fn backend(&self, _server: ServerHandle<'_>, _root: &Path) -> Box<dyn LanguageBackend> {
        unreachable!("availability builds no backend")
    }
}

#[test]
fn the_tools_are_available_on_an_extension_only_worktree_the_host_serves() {
    // Given an extension-only worktree, and an executor over a host serving its TOML file
    let worktree = tempfile::tempdir().expect("a temporary worktree");
    std::fs::write(worktree.path().join("app.toml"), "[server]\n").expect("a toml file");
    let mut supports = SupportRegistry::new();
    supports.register(Box::new(ATomlSupportWithAServer {
        id: LanguageId::new("demo-toml"),
    }));
    let executor = IndexLspExecutor::new(
        Arc::new(AnUndialledIndex),
        Arc::new(HostIndexedWorkspaces::with_supports(
            tddy_fs_testing::disk_fs(),
            Arc::new(supports),
        )),
        tddy_fs_testing::disk_fs(),
    );

    // When the session's tools ask whether the index serves the worktree
    let available = executor.is_available(worktree.path());

    // Then it does
    assert!(
        available,
        "the index tools were unavailable on a served extension-only worktree"
    );
}
