//! `PostSessionMessage` and `ReadSessionMessages` answered on this host (`#activity-wake` 5/5).
//!
//! Served to every session role, routed from `run_locally` ahead of the local runner as the stack
//! tools are. The caller is the session the exec-tool path authenticated; its project, its
//! orchestrator and the project's main session are read from the sessions' own records.
//!
//! - **Post.** The addressing rule ([`tddy_tool_engine_session_tools::session_message_tools`]) decides whether
//!   the caller may address the recipient; the message is then published on the host's
//!   notification bus as a `message` notification — the log records it, the waker and the long
//!   polls wake on it, and the web stream, Telegram and the desktop skip it.
//! - **Read** reads through the caller's inbox position
//!   ([`SessionWatchStore::read_messages`]), a reference into the log.
//! - **The inbox watch** a session that is not an orchestrator may hold is the child module
//!   [`inbox_watch`]: the watch tools are an orchestrator's, but a watch-tool call from such a
//!   session is served there rather than refused by the project-home role gate — `CreateSessionWatch`
//!   with the kind `message` alone creates only its inbox watch
//!   ([`tddy_session_activity::session_watches::WatchFilter::inbox_of`]), streamed by
//!   `tddy-tools monitor --kinds message`; any other watch it asks for is refused.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{json, Value};
use tddy_agent_launch::conversation_spawn::session_tool_role;
use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotification, SessionNotificationKind, SessionNotificationSource,
};
use tddy_daemon_kernel_api::api::UserDirs;
use tddy_rpc::Status;
use tddy_service_interface::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_session_activity_api::api::project_notifications::ProjectNotifications;
use tddy_session_activity_api::api::session_inbox::SessionFollowing;
use tddy_session_activity_api::api::session_labels::SessionLabels;
use tddy_session_activity_api::api::session_watches::WatchOwner;
use tddy_tool_engine_api::api::project_home_inbox::NO_NOTIFICATION_LOG;
use tddy_tool_engine_api::api::project_home_watch::NO_SESSION_WATCHES;
use tddy_tool_engine_api::api::session_tool_role::SessionToolRole;
use tddy_tool_engine_contract::ToolOutcome;
use tddy_tool_engine_session_tools::session_message_tools::{
    execute_session_message_tool, Addressable, MessageRefusal, PostMessageRequest,
    ReadMessagesRequest, SessionMessagePort, NO_SESSION_MESSAGES,
};
use tddy_worktree_service_rules::session_target::HomeCaller;

use super::ExecToolRpcHandler;
use crate::work_queue::activity::SessionPublisher;

mod inbox_watch;
mod remote_recipient;

use remote_recipient::Locating;

/// A served answer, as [`execute_session_message_tool`] answers the message tools — the
/// constructors are `tddy-tool-engine`'s, and these mirror them over its public fields.
fn outcome_ok(result_json: String) -> ToolOutcome {
    ToolOutcome {
        result_json,
        is_error: false,
        error_message: String::new(),
        job_id: String::new(),
        job_running: false,
    }
}

/// A refused call, as a tool refusal is answered: `is_error` with the reason, here and in the
/// result's `"error"` key.
fn outcome_err(message: impl Into<String>) -> ToolOutcome {
    let message = message.into();
    ToolOutcome {
        result_json: json!({ "error": message }).to_string(),
        is_error: true,
        error_message: message,
        job_id: String::new(),
        job_running: false,
    }
}

/// [`SessionMessagePort`] over this host, for one caller.
pub(super) struct DaemonSessionMessages {
    /// The filesystem port every session-directory, changeset and project read of this
    /// handler runs through, shared with the daemon that serves it.
    fs: Arc<dyn tddy_fs_contract::Fs>,
    /// The OS user the caller's sessions belong to: the only user its messages reach.
    os_user: String,
    /// Where the caller's and its recipients' records are read.
    sessions_base: PathBuf,
    /// Where the projects' registry is read, for the project's main session.
    tddy_data_dir: PathBuf,
    /// Where the user's projects live, as the host resolves it.
    user_dirs: Arc<dyn UserDirs>,
    /// The bus a posted message is published on; `None` on a host with none.
    bus: Option<SessionPublisher>,
    /// Names the sender the way every other surface does.
    labels: Arc<dyn SessionLabels>,
    /// The log the inboxes read; `None` on a host with none.
    notification_log: Option<Arc<dyn ProjectNotifications>>,
    /// The store the inboxes live in, beside the watches; `None` on a host with none.
    session_watches: Option<Arc<dyn SessionFollowing>>,
    /// The other connected hosts, where a recipient this host does not hold is looked for (n5).
    peers: remote_recipient::RecipientHosts,
}

/// The watches and log this host keeps, or the refusal a tool without them is answered.
fn inbox_parts<'a>(
    store: &'a Option<Arc<dyn SessionFollowing>>,
    log: &'a Option<Arc<dyn ProjectNotifications>>,
) -> Result<(&'a dyn SessionFollowing, &'a dyn ProjectNotifications), String> {
    let store = store
        .as_deref()
        .ok_or_else(|| NO_SESSION_WATCHES.to_string())?;
    let log = log
        .as_deref()
        .ok_or_else(|| NO_NOTIFICATION_LOG.to_string())?;
    Ok((store, log))
}

#[async_trait]
impl SessionMessagePort for DaemonSessionMessages {
    async fn post_message(
        &self,
        caller: &HomeCaller,
        request: PostMessageRequest,
    ) -> Result<Value, String> {
        tddy_session_activity_rules::session_messages::refuse_a_bad_message_text(&request.text)?;
        let bus = self
            .bus
            .as_ref()
            .ok_or_else(|| NO_SESSION_MESSAGES.to_string())?;
        let (watches, _) = inbox_parts(&self.session_watches, &self.notification_log)?;

        let CallerReach {
            addressable,
            orchestrator,
            orchestrator_host,
            main_session,
        } = self.reach_of(caller)?;
        let not_addressable = |to_session_id: &str| {
            MessageRefusal::NotAddressable {
                to_session_id: to_session_id.to_string(),
                addressable: addressable.clone(),
            }
            .to_string()
        };

        // The addressing rule: one project, one OS user, never oneself, and one of the caller's
        // own reaches — wherever the recipient runs.
        if request.to_session_id == caller.session_id {
            return Err(MessageRefusal::Oneself { addressable }.to_string());
        }
        let received = match &request.reply_to {
            Some(reply_to) => Some(
                watches
                    .received_message(&owner_of(caller, &self.os_user), reply_to)
                    .ok_or_else(|| {
                        MessageRefusal::NotReceived {
                            message_id: reply_to.clone(),
                        }
                        .to_string()
                    })?,
            ),
            None => None,
        };
        let recipient_host = self
            .recipient_host(
                caller,
                &request,
                orchestrator.as_deref(),
                orchestrator_host,
                received.as_ref(),
            )
            .await
            .map_err(|refusal| match refusal {
                Locating::NotAddressable => not_addressable(&request.to_session_id),
                Locating::Refused(reason) => reason,
            })?;
        let reaches = |to_session_id: &str| {
            addressable.any_visible_session
                || orchestrator.as_deref() == Some(to_session_id)
                || main_session.as_deref() == Some(to_session_id)
        };
        match &received {
            Some(received) => {
                if received.from_session_id != request.to_session_id
                    && !reaches(&request.to_session_id)
                {
                    return Err(not_addressable(&request.to_session_id));
                }
            }
            None => {
                if !reaches(&request.to_session_id) {
                    return Err(not_addressable(&request.to_session_id));
                }
            }
        }

        // The message is published on the bus: the log records it, the waker and the long polls
        // wake on it, and the surfaces that skip the source never show it.
        let message_id = format!("m-{}", uuid::Uuid::new_v4());
        let sent_at_unix_ms = tddy_daemon_kernel_api::api::now_unix_ms();
        bus.publish(SessionNotification {
            session_id: caller.session_id.clone(),
            os_user: self.os_user.clone(),
            label: self
                .labels
                .label_for(&self.sessions_base, &caller.session_id),
            kind: SessionNotificationKind::AttentionRequired,
            source: SessionNotificationSource::Message,
            text: request.text.clone(),
            agent: None,
            question: None,
            ended: None,
            activity_status: None,
            message: Some(
                tddy_daemon_kernel_api::api::session_notification::SessionMessage {
                    to_session_id: request.to_session_id.clone(),
                    message_id: message_id.clone(),
                    reply_to: request.reply_to.clone(),
                    text: request.text,
                    // A recipient on another host is relayed its message from this host's log, which
                    // keeps it until that host has taken it (n5).
                    to_daemon_instance_id: recipient_host,
                },
            ),
            activity: None,
            at_unix_ms: sent_at_unix_ms,
            captured: None,
            passphrase: None,
        })
        .await;
        Ok(json!({
            "message_id": message_id,
            "to_session_id": request.to_session_id,
            "sent_at_unix_ms": sent_at_unix_ms,
        }))
    }

    async fn read_messages(
        &self,
        caller: &HomeCaller,
        request: ReadMessagesRequest,
    ) -> Result<Value, String> {
        let (watches, _) = inbox_parts(&self.session_watches, &self.notification_log)?;
        let read = watches
            .read_messages(
                &owner_of(caller, &self.os_user),
                request.after_message_id.as_deref(),
                request.limit,
                tddy_daemon_kernel_api::api::now_unix_ms(),
            )
            .await?;
        Ok(json!({
            "messages": read
                .messages
                .iter()
                .map(|message| json!({
                    "seq": message.seq,
                    "message_id": message.message_id,
                    "from_session_id": message.from_session_id,
                    "from_daemon_instance_id": message
                        .from_daemon_instance_id
                        .clone()
                        .unwrap_or_else(|| self.peers.local_id.clone()),
                    "from": message.from,
                    "reply_to": message.reply_to,
                    "text": message.text,
                    "sent_at_unix_ms": message.sent_at_unix_ms,
                }))
                .collect::<Vec<_>>(),
            "lost": read.lost,
            "has_more": read.has_more,
        }))
    }
}

/// Who a caller may address, from its own records: its role, the orchestrator that started it and
/// that orchestrator's host when it is another, and the project's main session.
struct CallerReach {
    addressable: Addressable,
    orchestrator: Option<String>,
    orchestrator_host: Option<String>,
    main_session: Option<String>,
}

impl DaemonSessionMessages {
    /// `caller`'s reach, read from its session record, its changeset and the project registry.
    fn reach_of(&self, caller: &HomeCaller) -> Result<CallerReach, String> {
        let caller_dir = tddy_changeset_format::session_lifecycle::unified_session_dir_path(
            &self.sessions_base,
            &caller.session_id,
        );
        let caller_metadata = tddy_changeset_api::api::session_metadata::read_session_metadata_on(
            self.fs.as_ref(),
            &caller_dir,
        )
        .map_err(|e| format!("cannot read session {}'s record: {e}", caller.session_id))?;
        let changeset =
            tddy_changeset_api::api::store::read_changeset_on(self.fs.as_ref(), &caller_dir).ok();
        let orchestrator = changeset
            .as_ref()
            .and_then(|changeset| changeset.orchestrator_session_id.clone());
        let orchestrator_host = changeset
            .and_then(|changeset| changeset.orchestrator_daemon_instance_id)
            .map(|host| host.trim().to_string())
            .filter(|host| {
                !host.is_empty()
                    && *host != self.peers.local_id
                    && *host != self.peers.local_base_id
            });
        let main_session = self
            .user_dirs
            .projects_path_for_user(&self.os_user, Some(&self.tddy_data_dir))
            .and_then(|projects_dir| {
                tddy_projects::project_storage::find_project_on(
                    self.fs.as_ref(),
                    &projects_dir,
                    &caller.project_id,
                )
                .ok()
            })
            .flatten()
            .and_then(|project| project.home_session_id)
            .filter(|home| home != &caller.session_id);
        Ok(CallerReach {
            addressable: Addressable {
                any_visible_session: session_tool_role(&caller_metadata)
                    == SessionToolRole::ProjectHome,
                orchestrator_session_id: orchestrator.clone(),
                main_session_id: main_session.clone(),
            },
            orchestrator,
            orchestrator_host,
            main_session,
        })
    }
}

/// Whose inbox `caller`'s is on this host, for the OS user its token maps to.
fn owner_of(caller: &HomeCaller, os_user: &str) -> WatchOwner {
    WatchOwner {
        project_id: caller.project_id.clone(),
        session_id: caller.session_id.clone(),
        os_user: os_user.to_string(),
    }
}

impl ExecToolRpcHandler {
    /// Serve `req`'s message tool for its caller, a session of `sessions_base` of any role.
    pub(super) async fn run_session_message_tool(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
    ) -> Result<ExecuteToolResponse, Status> {
        let caller = message_caller(&self.fs, sessions_base, &req.session_id, &req.tool_name)?;
        let port = DaemonSessionMessages {
            fs: std::sync::Arc::clone(&self.fs),
            os_user: self.os_user_of(&req.session_token)?,
            sessions_base: sessions_base.to_path_buf(),
            tddy_data_dir: self.tddy_data_dir.clone(),
            user_dirs: Arc::clone(&self.user_dirs),
            bus: self.project_home_host.notification_bus.clone(),
            labels: Arc::clone(&self.project_home_host.labels),
            notification_log: self.project_home_host.notification_log.clone(),
            session_watches: self.project_home_host.session_watches.clone(),
            peers: remote_recipient::RecipientHosts {
                routing: self.peer_routing.clone(),
                local_id:
                    tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config(
                        &self.config,
                    ),
                local_base_id:
                    tddy_daemon_kernel_api::api::daemon_identity::local_base_instance_id_for_config(
                        &self.config,
                    ),
                session_token: req.session_token.clone(),
            },
        };
        let outcome =
            execute_session_message_tool(&port, &caller, &req.tool_name, &req.args_json).await;
        Ok(ExecuteToolResponse {
            result_json: outcome.result_json,
            is_error: outcome.is_error,
            error_message: outcome.error_message,
            job_id: outcome.job_id,
            job_running: outcome.job_running,
        })
    }
}

/// The calling session and its project, from its own record. A session whose record cannot be read
/// is refused: its project cannot be known.
fn message_caller(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: &Path,
    session_id: &str,
    tool_name: &str,
) -> Result<HomeCaller, Status> {
    let session_dir = tddy_changeset_format::session_lifecycle::unified_session_dir_path(
        sessions_base,
        session_id,
    );
    let metadata = tddy_changeset_api::api::session_metadata::read_session_metadata_on(
        fs.as_ref(),
        &session_dir,
    )
    .map_err(|e| {
        Status::permission_denied(format!(
            "tool {tool_name} is refused: cannot read session {session_id}'s record ({e})"
        ))
    })?;
    Ok(HomeCaller {
        session_id: session_id.to_string(),
        project_id: metadata.project_id,
    })
}
