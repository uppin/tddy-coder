//! The vault gate a work-item git tool and a work-queue tool pass before they reach GitHub
//! (`#vault-prompt` 5/5): run on the async side, before the tool's blocking work, so a locked vault
//! asks the calling session's owner and waits instead of failing inside the blocking op.
//!
//! Only a tool that reaches GitHub with a vault account settles: a Local gh project reads the
//! host's `gh` login, and a tool that only reads the queue (`work_queue_list`) reads no vault.

use tddy_accounts::vault_gate::VaultOperation;
use tddy_agent_launch::session_vault_settle::SessionVaultSettle;
use tddy_projects::project_storage::ProjectData;
use tddy_rpc::Status;

/// Settle `owner`'s vault for the tool `tool` called by `caller_session_id` on `project`, through
/// `settle` (`None`: nothing is asked and the tool reads the vault as it stands). `Ok` at once when
/// the tool does not reach GitHub, the project is Local gh or assigns no account, or the vault is
/// open.
// TODO(mid-session-vault-unlock): called by the stack tools and the work-item git tools in green.
#[allow(dead_code)]
pub(crate) async fn settle_before_github(
    settle: Option<&SessionVaultSettle>,
    project: &ProjectData,
    owner: &str,
    caller_session_id: &str,
    tool: &str,
    operation: VaultOperation,
) -> Result<(), Status> {
    let _ = (settle, project, owner, caller_session_id, tool, operation);
    todo!("TODO(mid-session-vault-unlock): settle the owner's vault before the tool reaches GitHub")
}
