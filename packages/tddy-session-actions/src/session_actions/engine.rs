//! The [`SessionActionEngine`] over the filesystem port: listing and invoking the actions of a
//! repository and a session.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;
use tddy_fs_contract::Fs;
use tddy_session_store_api::api::session_actions::{
    ActionListResult, ActionManifest, ActionSummaryLister, DiscoveryQuery, ListActionsResponse,
    SessionActionEngine, SessionActionsError, SessionDirActions,
};

use super::invoke::invoke_action_core;
use super::list::list_action_summaries_on;
use super::paths::{derive_repo_key, repo_actions_root};
use super::{
    invoke_action_in_session_dir_on, list_actions_in_session_dir, prevalidate_manifest_yaml,
};

/// The [`SessionActionEngine`] that reads manifests through the filesystem port and runs them on
/// the injected action runtime.
pub struct FsSessionActionEngine {
    fs: Arc<dyn Fs>,
}

impl FsSessionActionEngine {
    pub fn new(fs: Arc<dyn Fs>) -> Self {
        Self { fs }
    }
}

impl ActionSummaryLister for FsSessionActionEngine {
    fn list_action_summaries(
        &self,
        session_dir: Option<&Path>,
        repo_root: Option<&Path>,
        tddy_data_dir: &Path,
        query: &DiscoveryQuery,
    ) -> Result<ActionListResult, SessionActionsError> {
        list_action_summaries_on(&*self.fs, session_dir, repo_root, tddy_data_dir, query)
    }
}

impl SessionActionEngine for FsSessionActionEngine {
    fn invoke_action(
        &self,
        session_dir: Option<&Path>,
        repo_root: Option<&Path>,
        tddy_data_dir: &Path,
        action_id: &str,
        data_json: &str,
    ) -> Result<Value, SessionActionsError> {
        let store_root = repo_store_root(&*self.fs, tddy_data_dir, repo_root);
        invoke_action_core(
            &*self.fs,
            session_dir,
            store_root.as_deref(),
            repo_root,
            action_id,
            data_json,
        )
    }
}

impl SessionDirActions for FsSessionActionEngine {
    fn list_actions_in_session_dir(
        &self,
        session_dir: &Path,
        query: &DiscoveryQuery,
    ) -> Result<ListActionsResponse, SessionActionsError> {
        list_actions_in_session_dir(&*self.fs, session_dir, query)
    }

    fn invoke_action_in_session_dir(
        &self,
        session_dir: &Path,
        action_id: &str,
        data_json: &str,
    ) -> Result<Value, SessionActionsError> {
        invoke_action_in_session_dir_on(&*self.fs, session_dir, action_id, data_json)
    }

    fn prevalidate_manifest_yaml(&self, yaml: &str) -> Result<ActionManifest, String> {
        prevalidate_manifest_yaml(yaml)
    }
}

/// The per-repo action store of `repo_root`, keyed by its canonical path where it has one and by
/// the path as given where it does not.
pub(super) fn repo_store_root(
    fs: &dyn Fs,
    tddy_data_dir: &Path,
    repo_root: Option<&Path>,
) -> Option<PathBuf> {
    repo_root.map(|r| {
        let canon = fs.canonicalize(r).unwrap_or_else(|_| r.to_path_buf());
        repo_actions_root(tddy_data_dir, &derive_repo_key(&canon))
    })
}
