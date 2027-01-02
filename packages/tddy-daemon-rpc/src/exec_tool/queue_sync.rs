//! Item state for a queue on another daemon (`#queue-truth` 4/12), over the peer forward.
//!
//! - **Sending.** [`PeerQueueRoutes`] is this daemon's [`QueueHostRoutes`]: a route for an OS user
//!   calls the queue's host with an `ExecuteTool` under the internal name [`APPLY_ITEM_SIGNALS`],
//!   forwarded through `PeerRouting::rpc_served_by_peer` like a relay call, carrying a relay token
//!   minted for the user's GitHub login. The host's answer is the acknowledgement: an error keeps
//!   the batch in the sender's outbox.
//! - **Receiving.** [`ExecToolRpcHandler::serve_item_signals`] answers that name, as the relay's
//!   names are answered: only to a peer over the common room, addressed at this host, naming no
//!   session, and carrying a relay token for the user the body names. The batch is applied through
//!   the [`RemoteSignalsApplier`] the daemon attached.
//!
//! It is neither the notification relay nor a hook-log follower, whose silent paths lost the state
//! this call exists to carry.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_rpc::Status;
use tddy_service_interface::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_session_activity_rules::notification_relay::is_relay_tool;
use tddy_work_queue_api::api::state_sync::{
    QueueHostRoute, QueueHostRoutes, RemoteItemSignals, RemoteSignalsApplier, RouteError,
    StateSyncError,
};
use tddy_work_queue_rules::sync_wire::{
    decode_ack, decode_call, encode_ack, encode_call, is_queue_sync_tool, ItemSignalsAck,
    APPLY_ITEM_SIGNALS,
};

use super::notification_relay::RelayCredentials;
use super::ExecToolRpcHandler;

/// Whether `tool_name` is one of the internal names answered only to a peer daemon over the common
/// room: the notification relay's and the item-state call's. Never a tool.
pub(super) fn is_peer_only_tool(tool_name: &str) -> bool {
    is_relay_tool(tool_name) || is_queue_sync_tool(tool_name)
}

/// This daemon's routes to the daemons that hold queues.
pub struct PeerQueueRoutes {
    credentials: RelayCredentials,
    config: DaemonConfig,
}

impl PeerQueueRoutes {
    pub(super) fn new(credentials: RelayCredentials, config: DaemonConfig) -> Self {
        Self {
            credentials,
            config,
        }
    }
}

impl QueueHostRoutes for PeerQueueRoutes {
    fn route_for(&self, os_user: &str) -> Option<Arc<dyn QueueHostRoute>> {
        let github_user = self
            .config
            .users
            .mapping_for_os_user(os_user)
            .map(|mapping| mapping.github_user)?;
        Some(Arc::new(PeerQueueRoute {
            credentials: self.credentials.clone(),
            github_user,
        }))
    }
}

/// The call to a queue's host for one user.
struct PeerQueueRoute {
    credentials: RelayCredentials,
    github_user: String,
}

#[async_trait]
impl QueueHostRoute for PeerQueueRoute {
    async fn deliver(
        &self,
        queue_daemon_instance_id: &str,
        batch: &RemoteItemSignals,
    ) -> Result<(), RouteError> {
        // The recorded host id — a durable id on a daemon that mints its routing id per run — is
        // resolved to the id the host's current run answers under, as the relay does.
        let host = self
            .credentials
            .routing
            .eligible_daemon_source()
            .routing_instance_id_of(&tddy_host_service_api::api::multi_host::DaemonInstanceId(
                queue_daemon_instance_id.to_string(),
            ))
            .map(|routed| routed.0)
            .unwrap_or_else(|| queue_daemon_instance_id.to_string());
        let call = encode_call(&batch.to_call(&self.github_user)).map_err(RouteError)?;
        let answer = self
            .credentials
            .call(&host, APPLY_ITEM_SIGNALS, &self.github_user, call)
            .await
            .map_err(RouteError)?;
        decode_ack(&answer.result_json)
            .map(drop)
            .map_err(RouteError)
    }
}

impl ExecToolRpcHandler {
    /// This daemon's routes to the daemons that hold queues.
    pub fn queue_host_routes(&self) -> Arc<dyn QueueHostRoutes> {
        Arc::new(PeerQueueRoutes::new(
            self.relay_credentials(),
            self.config.clone(),
        ))
    }

    /// Take item state for this daemon's queues through `applier`. A second attach is ignored.
    pub fn attach_remote_signals(&self, applier: Arc<dyn RemoteSignalsApplier>) {
        if self.project_home_host.queue_sync.set(applier).is_err() {
            log::error!("the remote item-state applier was attached twice; keeping the first");
        }
    }

    /// Answer the item-state call of a peer: apply its batch to the queue of the user the relay
    /// token names, and answer once it is applied.
    pub(super) async fn serve_item_signals(
        &self,
        req: ExecuteToolRequest,
    ) -> Result<ExecuteToolResponse, Status> {
        let call = decode_call(&req.args_json).map_err(Status::invalid_argument)?;
        self.refuse_a_call_without_a_relay_token(&req.session_token, &call.github_user)?;
        let (os_user, _) = self.relayed_user(&call.github_user)?;
        let applier = self.project_home_host.queue_sync.get().ok_or_else(|| {
            Status::failed_precondition("this host does not take item state for its queues")
        })?;
        let batch = RemoteItemSignals::from_call(call);
        let changes = applier
            .apply_remote(&os_user, &batch)
            .await
            .map_err(status_of)?;
        Ok(ExecuteToolResponse {
            result_json: encode_ack(&ItemSignalsAck {
                applied: changes.len(),
            })
            .map_err(Status::internal)?,
            is_error: false,
            error_message: String::new(),
            job_id: String::new(),
            job_running: false,
        })
    }
}

fn status_of(error: StateSyncError) -> Status {
    match error {
        StateSyncError::NoQueue { .. } => Status::not_found(error.to_string()),
        StateSyncError::Refused(_) => Status::failed_precondition(error.to_string()),
        StateSyncError::Store(_) => Status::internal(error.to_string()),
    }
}
