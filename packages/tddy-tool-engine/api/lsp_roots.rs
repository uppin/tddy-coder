//! What the three LSP root tools need from their host.

use std::path::PathBuf;

use async_trait::async_trait;
use serde::Deserialize;
use tddy_worktree_service_rules::session_target::HomeCaller;

/// `AddLspRoot`'s arguments.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddLspRootArgs {
    /// An absolute path.
    pub root: String,
    pub reason: String,
}

/// How an added root stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddedRoot {
    /// In reach (or allowed by the operator): recorded, and its index is warming.
    Added,
    /// Out of reach, and the operator denied it or did not answer.
    Refused,
}

/// What the tools need from the daemon.
#[async_trait]
pub trait LspRootPort: Send + Sync {
    /// Add `args.root` for `caller`, asking the operator first when it is out of reach.
    ///
    /// The default refuses, so a port that serves no LSP need not name it.
    async fn add_lsp_root(
        &self,
        caller: &HomeCaller,
        args: AddLspRootArgs,
    ) -> Result<AddedRoot, String> {
        let _ = (caller, args);
        Err("this host serves no LSP roots".to_string())
    }

    /// Remove a root `caller` added. An error names why: it never added it.
    async fn remove_lsp_root(&self, caller: &HomeCaller, root: PathBuf) -> Result<(), String> {
        let _ = (caller, root);
        Err("this host serves no LSP roots".to_string())
    }

    /// The roots `caller` added.
    async fn list_lsp_roots(&self, caller: &HomeCaller) -> Result<Vec<PathBuf>, String> {
        let _ = caller;
        Err("this host serves no LSP roots".to_string())
    }
}
