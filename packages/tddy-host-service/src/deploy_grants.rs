//! The deploy-grants port's implementation (`#remote-deploy` 1/8): the grants this host holds for
//! its deployment profiles, persisted in one file per OS user under the tddy data dir.

use std::io;
use std::path::PathBuf;

pub use tddy_host_service_api::api::deploy_grants::{
    CrossHostGrant, DeployGrants, GrantRequest, GrantedBy,
};

/// The grants held on this host.
pub struct DeployGrantStore {
    grants_file: PathBuf,
}

impl DeployGrantStore {
    /// The grants persisted in `grants_file`, read when the store opens. A missing file holds no
    /// grant; a file that cannot be read or parsed is an error, never an empty store.
    pub fn open(grants_file: PathBuf) -> io::Result<Self> {
        // TODO(cross-host-approval): implement — load the persisted grants.
        Ok(Self { grants_file })
    }
}

impl DeployGrants for DeployGrantStore {
    fn grant(&self, request: GrantRequest) -> io::Result<CrossHostGrant> {
        // TODO(cross-host-approval): implement — reuse a held grant, else add one and persist.
        let _ = (&self.grants_file, request);
        todo!("cross-host-approval: grant")
    }

    fn covers(
        &self,
        requesting_session_id: &str,
        requesting_daemon_instance_id: &str,
        profile_id: &str,
    ) -> Option<CrossHostGrant> {
        // TODO(cross-host-approval): implement — the grant for this session, host and profile.
        let _ = (
            requesting_session_id,
            requesting_daemon_instance_id,
            profile_id,
        );
        todo!("cross-host-approval: covers")
    }

    fn grants(&self, issued_for: &str) -> Vec<CrossHostGrant> {
        // TODO(cross-host-approval): implement — the grants of `issued_for`.
        let _ = issued_for;
        todo!("cross-host-approval: grants")
    }

    fn revoke(&self, issued_for: &str, grant_id: &str) -> io::Result<bool> {
        // TODO(cross-host-approval): implement — drop the grant and persist.
        let _ = (issued_for, grant_id);
        todo!("cross-host-approval: revoke")
    }
}
