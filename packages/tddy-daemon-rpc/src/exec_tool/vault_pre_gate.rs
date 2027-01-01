//! The vault gate a work-item git tool and a work-queue tool pass before they reach GitHub
//! (`#vault-prompt` 5/5): run on the async side, before the tool's blocking work, so a locked vault
//! asks the calling session's owner and waits instead of failing inside the blocking op.
//!
//! Only a tool reaching GitHub with a vault account settles: a Local gh project reads the
//! host's `gh` login, and a tool that only reads the queue (`work_queue_list`) reads no vault.

use tddy_accounts_api::api::VaultOperation;
use tddy_accounts_records::PROVIDER_GITHUB;
use tddy_agent_launch::session_vault_settle::SessionVaultSettle;
use tddy_projects::project_storage::ProjectData;
use tddy_rpc::Status;

/// Settle `owner`'s vault for the tool `tool` called by `caller_session_id` on `project`, through
/// `settle` (`None`: nothing is asked and the tool reads the vault as it stands). `Ok` at once when
/// the tool does not reach GitHub, the project is Local gh or assigns no account, or the vault is
/// open.
pub(crate) async fn settle_before_github(
    settle: Option<&SessionVaultSettle>,
    project: &ProjectData,
    owner: &str,
    caller_session_id: &str,
    tool: &str,
    operation: VaultOperation,
) -> Result<(), Status> {
    // The host's `gh` login answers a Local gh project: no vault is read, so none is settled.
    if project.local_gh {
        return Ok(());
    }
    // No vault account assigned: the tool reaches no vault.
    if project
        .accounts
        .iter()
        .all(|assignment| assignment.provider != PROVIDER_GITHUB)
    {
        return Ok(());
    }
    let Some(settle) = settle else {
        return Ok(());
    };
    log::info!(
        "tool {tool} settles {owner}'s credential vault for its GitHub read, asked in session \
         {caller_session_id}"
    );
    settle
        .mid_session(owner, caller_session_id, operation)
        .await
}
