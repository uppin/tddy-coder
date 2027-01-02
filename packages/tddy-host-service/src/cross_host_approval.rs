//! The cross-host approval port's implementation (`#remote-deploy` 1/9): a grant store persisted on
//! this host, and one prompt raised through the host-prompt registry when no grant covers a request.
//!
//! Kept out of `operator_prompt_store.rs`, which is over its line budget
//! (`docs/code-issues/oversized-file-operator-prompt-store.md`); this node only registers the
//! prompt kind there.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

pub use tddy_host_service_api::api::cross_host_approval::{
    ApprovalOutcome, ApprovalRequest, CrossHostApproval, CrossHostGrant, GrantScope,
};

use crate::host_prompts::{HostPromptRegistry, PROMPT_TTL};

/// Grants held on this host, and the prompts that create them.
pub struct CrossHostApprovals {
    prompts: Arc<dyn HostPromptRegistry>,
    grants_file: PathBuf,
    prompt_ttl: Duration,
}

impl CrossHostApprovals {
    /// Grants persisted in `grants_file` (one per OS user, under the tddy home); prompts raised
    /// through `prompts`.
    pub fn new(prompts: Arc<dyn HostPromptRegistry>, grants_file: PathBuf) -> Self {
        Self {
            prompts,
            grants_file,
            prompt_ttl: PROMPT_TTL,
        }
    }

    /// How long an approval prompt stays answerable.
    pub fn with_prompt_ttl(mut self, ttl: Duration) -> Self {
        self.prompt_ttl = ttl;
        self
    }
}

#[async_trait::async_trait]
impl CrossHostApproval for CrossHostApprovals {
    async fn require(&self, request: ApprovalRequest) -> ApprovalOutcome {
        // TODO(cross-host-approval): implement — a covering grant, else one prompt and its outcome.
        let _ = (&self.prompts, &self.grants_file, self.prompt_ttl, request);
        todo!("cross-host-approval: require")
    }

    fn grants(&self, issued_for: &str) -> Vec<CrossHostGrant> {
        // TODO(cross-host-approval): implement — read the persisted grants of `issued_for`.
        let _ = issued_for;
        todo!("cross-host-approval: grants")
    }

    fn revoke(&self, issued_for: &str, grant_id: &str) -> bool {
        // TODO(cross-host-approval): implement — drop the grant and persist.
        let _ = (issued_for, grant_id);
        todo!("cross-host-approval: revoke")
    }
}
