//! Where an exec tool actually runs on this daemon: a sandboxed session's jail, a session's own
//! checkout, or the agent clone this daemon hosts for another daemon's session.
//!
//! Shared by the session host — a roster agent's own turn loop runs its tools through here — and by
//! `tddy-daemon-rpc`'s exec-tool family, so the RPC and the agent loop take exactly one path.

mod local_exec_tool_dispatch;
mod user_tool_shells;

pub(crate) use user_tool_shells::{BackendUserToolShells, UserToolShells};

use std::path::Path;
use std::sync::Arc;

use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_daemon_sandbox::api::{
    ToolDispatchOutcome, WorkspaceSandbox, WorkspaceSandboxProvisioner,
};
use tddy_daemon_sandbox::workspace_tool_sandbox::WorkspaceSandboxRegistry;
use tddy_git_exec_contract::GitResolver;
use tddy_remote_shell_api::api::SshShells;
use tddy_service_interface::proto::exec_tools::ExecuteToolRequest;
use tddy_service_interface::proto::exec_tools::ExecuteToolResponse;
use tddy_subagent_worktree_api::api::conversation_id::ConversationId;
use tddy_subagent_worktree_api::api::conversation_worktrees::ConversationWorktreeSource;
use tddy_task_api::api::Tasks;
use tddy_tool_engine_api::api::exec_tools::ExecToolCall;
use tddy_tool_engine_api::api::outcome::ToolOutcome;
use tddy_tool_engine_api::api::session_tools::SessionTools;
use tddy_tool_engine_api::api::shell_exec_tools::ShellExecToolCall;

use super::agent_roster;
use super::jail_relaunch::JailRelaunch;
use crate::workspace_session;
use tddy_session_agents::session_agent_clone::{HostedAgentClones, HostedClone};
use tddy_tool_engine_call_log::tool_call_log::{append_tool_call_on, ToolCallRecord};

/// Why a host with no conversation worktree source refuses a conversation's call.
const NO_WORKTREE_SOURCE: &str = "this host has no conversation worktree source installed";
/// What a refused conversation call says it will not do instead.
const NO_SESSION_WORKTREE_FALLBACK: &str =
    "refusing to run the call in the session worktree instead";

/// What [`LocalExecTools`] is built over; each field is the one of the same name there.
pub(crate) struct LocalExecToolsPorts {
    pub(crate) task_registry: Arc<dyn Tasks>,
    pub(crate) workspace_sandboxes: Arc<WorkspaceSandboxRegistry>,
    pub(crate) workspace_sandbox_provisioner: Arc<dyn WorkspaceSandboxProvisioner>,
    pub(crate) jail_relaunch: Arc<JailRelaunch>,
    pub(crate) hosted_agent_clones: Arc<HostedAgentClones>,
    pub(crate) user_shells: Arc<dyn UserToolShells>,
    pub(crate) ssh_shells: Option<Arc<dyn SshShells>>,
    pub(crate) session_tools: Option<SessionTools>,
    pub(crate) git: GitResolver,
    pub(crate) fs: Arc<dyn tddy_fs_contract::Fs>,
}

/// The three places this daemon runs a tool, and the registry every run is recorded in.
///
/// Shared, not copied: `Clone` hands out the same task registry, jails and hosted clones, so a
/// tool run through a clone of this is one the rest of the daemon can see and cancel.
#[derive(Clone)]
pub struct LocalExecTools {
    task_registry: Arc<dyn Tasks>,
    workspace_sandboxes: Arc<WorkspaceSandboxRegistry>,
    /// What builds a jail, held here so a session whose jail died mid-call can be given a new one
    /// on the spot — this is the only layer beneath all three ways a tool call arrives.
    workspace_sandbox_provisioner: Arc<dyn WorkspaceSandboxProvisioner>,
    /// Shared, so two calls that watch the same jail die rebuild it once between them.
    jail_relaunch: Arc<JailRelaunch>,
    hosted_agent_clones: Arc<HostedAgentClones>,
    /// Resolves a cross-user `RemoteShell` when the host is supervised and tools must not run
    /// inside the daemon's own account.
    user_shells: Arc<dyn UserToolShells>,
    /// Opens the shell of a session on an ssh host. `None` refuses every call of such a session.
    ssh_shells: Option<Arc<dyn SshShells>>,
    /// What runs a tool outside a jail. `None` refuses every such call.
    session_tools: Option<SessionTools>,
    /// The git a conversation's worktree is prepared with.
    git: GitResolver,
    /// The filesystem port every session-directory read and jail provisioning runs through.
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    /// What keeps a conversation's calls in a worktree of its own. `None` refuses every call that
    /// names a conversation.
    conversation_worktrees: Option<Arc<dyn ConversationWorktreeSource>>,
}

impl LocalExecTools {
    /// Run conversations' calls in worktrees `source` keeps (builder).
    #[must_use]
    pub(crate) fn with_conversation_worktrees(
        mut self,
        source: Option<Arc<dyn ConversationWorktreeSource>>,
    ) -> Self {
        self.conversation_worktrees = source;
        self
    }

    /// The installed conversation worktree source, when there is one.
    #[must_use]
    pub fn conversation_worktrees(&self) -> Option<&dyn ConversationWorktreeSource> {
        self.conversation_worktrees.as_deref()
    }

    #[must_use]
    pub(crate) fn new(ports: LocalExecToolsPorts) -> Self {
        let LocalExecToolsPorts {
            task_registry,
            workspace_sandboxes,
            workspace_sandbox_provisioner,
            jail_relaunch,
            hosted_agent_clones,
            user_shells,
            ssh_shells,
            session_tools,
            git,
            fs,
        } = ports;
        Self {
            task_registry,
            workspace_sandboxes,
            workspace_sandbox_provisioner,
            jail_relaunch,
            hosted_agent_clones,
            user_shells,
            ssh_shells,
            session_tools,
            git,
            fs,
            conversation_worktrees: None,
        }
    }

    /// Where `session_id`'s tools run: its own jail, or the checkout on this host.
    ///
    /// Read from what this daemon persisted about the session rather than from the request, because
    /// the request is the caller's claim and the metadata is the session's. A `workspace` session
    /// that recorded `sandbox: true` is served by the jail registered for it and by nothing else.
    async fn exec_tool_route(&self, session_dir: &Path, session_id: &str) -> ExecToolRoute {
        let meta = match tddy_core::read_session_metadata_on(&*self.fs, session_dir) {
            Ok(meta) => meta,
            // The callers all resolved this session's worktree out of this same file moments ago, so
            // an unreadable one here is a transient failure rather than a session that is not
            // sandboxed — and "assume unconfined" is the wrong guess to make about a jail.
            Err(e) => {
                return ExecToolRoute::Refused(format!(
                    "session {session_id}: cannot tell whether this session is sandboxed \
                     (.session.yaml unreadable: {e}); refusing to run its tools on the host"
                ))
            }
        };
        let sandboxed_workspace = meta
            .session_type
            .as_deref()
            .is_some_and(tddy_coding_agent_specs::is_no_agent_session_type)
            && meta.sandbox == Some(true);
        if !sandboxed_workspace {
            return ExecToolRoute::HostWorktree;
        }
        match self.workspace_sandboxes.get(session_id).await {
            Some(jail) => ExecToolRoute::Jail(jail),
            None => ExecToolRoute::Refused(format!(
                "session {session_id} is sandboxed and this daemon holds no jail for it; \
                 refusing to run its tools on the host worktree"
            )),
        }
    }

    /// Run one tool call for `req`'s session and durably record it.
    ///
    /// A tool failure is carried in the returned response, never raised as an RPC error: only
    /// routing and auth failures are RPC errors, so an agent can tell "the tool said no" from "the
    /// call never reached the tool".
    ///
    /// The single choke point for every exec tool this daemon serves out of its own sessions —
    /// `ExecuteTool`, `StreamExecuteTool`, and a roster agent's own loop
    /// ([`DaemonSessionHost::local_agent_codebase_access`](super::DaemonSessionHost::local_agent_codebase_access)) — which is why a sandboxed workspace session is
    /// routed to its jail here rather than three times over. `worktree_root` is where the tool runs
    /// when it runs on this host; inside the jail the same checkout is mounted at that very path.
    pub async fn run_exec_tool_locally(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
        worktree_root: &Path,
        os_user: &str,
    ) -> ExecuteToolResponse {
        let session_dir = unified_session_dir_path(sessions_base, &req.session_id);
        let response = match req.conversation_id.is_empty() {
            true => {
                self.route_tool(req, sessions_base, worktree_root, &session_dir, os_user)
                    .await
            }
            false => {
                self.run_in_conversation_worktree(
                    req,
                    sessions_base,
                    worktree_root,
                    &session_dir,
                    os_user,
                )
                .await
            }
        };

        // Durably record the tool call (non-fatal on failure). One log for both routes: which side
        // of the jail boundary a call ran on does not change that it is the session's tool call.
        let record = ToolCallRecord {
            task_id: response.job_id.clone(),
            tool_name: req.tool_name.clone(),
            args_json: req.args_json.clone(),
            result_json: response.result_json.clone(),
            is_error: response.is_error,
            error_message: response.error_message.clone(),
            job_running: response.job_running,
            created_unix_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
        };
        if let Err(e) = append_tool_call_on(&*self.fs, &session_dir, &record) {
            log::warn!(
                "tool_call_log: failed to persist tool call for session {}: {}",
                req.session_id,
                e
            );
        }

        response
    }

    /// Run `req`'s tool where this session's tools run — its jail, or `worktree_root` on this host.
    async fn route_tool(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
        worktree_root: &Path,
        session_dir: &Path,
        os_user: &str,
    ) -> ExecuteToolResponse {
        match self.exec_tool_route(session_dir, &req.session_id).await {
            ExecToolRoute::HostWorktree => {
                let meta = tddy_core::read_session_metadata_on(&*self.fs, session_dir).ok();
                let ssh_host = meta
                    .as_ref()
                    .and_then(|m| m.ssh_config_host.as_deref())
                    .unwrap_or("");
                // `None` is this process's own files.
                let shell = if !ssh_host.is_empty() {
                    let Some(ssh_shells) = self.ssh_shells.as_deref() else {
                        return refused(format!(
                            "session {}: this host has no ssh shells installed, so a tool cannot \
                             run on ssh host {ssh_host}",
                            req.session_id
                        ));
                    };
                    Some(ssh_shells.ssh_shell(ssh_host))
                } else {
                    match self.user_shells.shell_for(os_user) {
                        Ok(shell) => shell,
                        Err(reason) => return refused(reason),
                    }
                };
                let Some(tools) = self.session_tools.as_ref() else {
                    return refused_without_exec_tools(&req.tool_name);
                };
                let outcome = match shell {
                    Some(shell) => {
                        let root = worktree_root.to_string_lossy();
                        tools
                            .over_shell
                            .execute_over(
                                shell,
                                ShellExecToolCall {
                                    root: &root,
                                    tool_name: &req.tool_name,
                                    args_json: &req.args_json,
                                    tasks: &*self.task_registry,
                                    session_id: &req.session_id,
                                },
                            )
                            .await
                    }
                    // A path that is not UTF-8 is run over the empty root, and fails there.
                    None => {
                        self.execute_on_this_host(
                            tools,
                            Path::new(worktree_root.to_str().unwrap_or("")),
                            req,
                        )
                        .await
                    }
                };
                response_of(outcome)
            }
            ExecToolRoute::Jail(jail) => match jail.execute_tool(req).await {
                ToolDispatchOutcome::Ran(response) => response,
                // The jail died, not the tool — the one failure that is repairable here.
                ToolDispatchOutcome::TransportFailed(reason) => {
                    self.retry_in_a_rebuilt_jail(req, sessions_base, &jail, &reason)
                        .await
                }
            },
            ExecToolRoute::Refused(reason) => refused(reason),
        }
    }

    /// Run a subagent conversation's call in that conversation's worktree, and carry what the call
    /// changed on the result. The rule itself — which root, when to commit — is the installed
    /// conversation worktree source's ([`SessionConversations::open_call`]); this only supplies the
    /// route.
    ///
    /// [`SessionConversations::open_call`]: tddy_subagent_worktree_api::api::conversation_worktrees::SessionConversations::open_call
    async fn run_in_conversation_worktree(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
        worktree_root: &Path,
        session_dir: &Path,
        os_user: &str,
    ) -> ExecuteToolResponse {
        let conversation = match ConversationId::parse(&req.conversation_id) {
            Ok(conversation) => conversation,
            Err(unsafe_id) => return refused(unsafe_id.to_string()),
        };
        let git = match (self.git)() {
            Ok(git) => git,
            Err(error) => return refused(error.to_string()),
        };
        let Some(source) = self.conversation_worktrees.as_ref() else {
            return refused(format!(
                "conversation {conversation}: {NO_WORKTREE_SOURCE}; {NO_SESSION_WORKTREE_FALLBACK}"
            ));
        };
        let worktrees = source.of_session(
            git,
            std::sync::Arc::clone(&self.fs),
            worktree_root,
            &req.session_id,
        );
        let call = match worktrees.open_call(&conversation, &req.tool_name).await {
            Ok(call) => call,
            Err(e) => {
                return refused(format!(
                    "conversation {conversation}: its worktree could not be prepared ({e}); {}",
                    NO_SESSION_WORKTREE_FALLBACK
                ))
            }
        };
        let root = call.root().to_path_buf();
        let at_root = request_at(req, &root, worktree_root);
        let response = self
            .route_tool(&at_root, sessions_base, &root, session_dir, os_user)
            .await;
        let result_json = call.finish(&response.result_json).await;
        ExecuteToolResponse {
            result_json,
            ..response
        }
    }

    /// Rebuild the jail a call just died in, and run that call in the replacement.
    ///
    /// Exactly once, and only for a transport failure. A jail whose channel broke refuses every
    /// later call of that session for the life of the daemon
    /// (`docs/ft/daemon/remote-codebase-mode.md` § Workspace tool sandbox), so the
    /// choice here is between one rebuild and a session that can no longer run a tool. A second
    /// failure is not a transient: the replacement is a freshly spawned runner, and a host that
    /// cannot keep one alive will not keep the third one alive either — so it is reported, and
    /// the caller decides.
    ///
    /// What it never becomes is a way onto the host worktree. A rebuild that cannot be made, or a
    /// replacement that dies the same way, answers with the failure — the session asked to be
    /// confined, and the one outcome nobody can see afterwards is a tool that ran unconfined.
    async fn retry_in_a_rebuilt_jail(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
        dead: &Arc<dyn WorkspaceSandbox>,
        reason: &str,
    ) -> ExecuteToolResponse {
        let rebuilt = match workspace_session::workspace_sandbox_spec(
            &*self.fs,
            sessions_base,
            &req.session_id,
        ) {
            Ok(spec) => {
                self.jail_relaunch
                    .rebuild(
                        &self.workspace_sandboxes,
                        self.workspace_sandbox_provisioner.as_ref(),
                        &spec,
                        dead,
                    )
                    .await
            }
            Err(status) => Err(status.message().to_string()),
        };
        let rebuilt = match rebuilt {
            Ok(jail) => jail,
            Err(e) => {
                return refused(format!(
                    "{reason}, and its jail could not be rebuilt ({e}); refusing to run it on the \
                     host worktree instead"
                ))
            }
        };
        match rebuilt.execute_tool(req).await {
            ToolDispatchOutcome::Ran(response) => response,
            ToolDispatchOutcome::TransportFailed(again) => refused(format!(
                "{again}, in a jail rebuilt moments earlier because the first one failed the same \
                 way; refusing to run it on the host worktree instead"
            )),
        }
    }

    /// The clone this daemon hosts for `session_id`, when it holds one.
    ///
    /// What makes an exec tool addressed at this daemon for another daemon's session resolvable at
    /// all: the session lives elsewhere, so the ordinary "resolve the worktree from my own sessions
    /// base" would find nothing.
    pub fn hosted_clone_for(&self, session_id: &str) -> Option<Arc<HostedClone>> {
        self.hosted_agent_clones.get(session_id)
    }

    /// Serve one exec tool for a session whose checkout this daemon holds as an agent clone.
    ///
    /// This is where the read/write split actually happens, so the agent's own turn loop and an
    /// exec-tool RPC addressed here take exactly one path. A read is answered from the clone with no
    /// round trip — which is the entire reason for placing an agent on this host — and a mutation is
    /// proxied to the facilitating daemon's authoritative worktree.
    ///
    /// Which tree is worked is settled by the clone link rather than by the caller: a hosted clone is
    /// a checkout this daemon built for exactly one session on exactly one peer, at the request of a
    /// `StartSession` it already authenticated, so the request cannot select any other tree and the
    /// OS user the tools run as was settled then. *Who may drive them* is settled by the caller's
    /// session token, which every path into here — the RPC handlers and this daemon's own agent turn
    /// loop — establishes before this is reached: the mutating half proxies to the facilitating
    /// daemon under the clone's stored credential, so an unauthenticated caller reaching here would
    /// be writing into another host's authoritative worktree under a credential it never held.
    ///
    /// TODO(session-agent-roster): narrow that to a session-scoped tool token — audience = this
    /// clone's session, exec-tool methods only — which is the same credential the split placement's
    /// trust model already wants and `docs/dev/TODO.md` already records.
    pub async fn run_hosted_clone_tool(
        &self,
        req: &ExecuteToolRequest,
        clone: &HostedClone,
    ) -> ExecuteToolResponse {
        if !agent_roster::agent_tool_reads_the_clone(&req.tool_name) {
            return match clone
                .execute_tool_on_facilitator(&req.tool_name, &req.args_json)
                .await
            {
                Ok(result_json) => ExecuteToolResponse {
                    result_json,
                    is_error: false,
                    error_message: String::new(),
                    job_id: String::new(),
                    job_running: false,
                },
                // Carried in the response rather than raised, exactly as a locally-run tool failure
                // is: the agent asked for a tool and the tool did not happen, which is a tool result
                // and not a transport failure.
                Err(status) => ExecuteToolResponse {
                    result_json: serde_json::json!({ "error": status.message() }).to_string(),
                    is_error: true,
                    error_message: status.message().to_string(),
                    job_id: String::new(),
                    job_running: false,
                },
            };
        }
        let Some(tools) = self.session_tools.as_ref() else {
            return refused_without_exec_tools(&req.tool_name);
        };
        response_of(
            self.execute_on_this_host(tools, &clone.worktree_path, req)
                .await,
        )
    }

    /// Run `req`'s tool on the checkout at `worktree_root` on this host.
    async fn execute_on_this_host(
        &self,
        tools: &SessionTools,
        worktree_root: &Path,
        req: &ExecuteToolRequest,
    ) -> ToolOutcome {
        tools
            .local
            .execute(ExecToolCall {
                fs: &*self.fs,
                worktree_root,
                tool_name: &req.tool_name,
                args_json: &req.args_json,
                tasks: &*self.task_registry,
                session_id: &req.session_id,
                extra_env: &[],
            })
            .await
    }
}

/// `req` as it must reach a jail that runs it at `root`.
///
/// A jail finds a conversation's root itself, from the `conversation_id` the request carries, and
/// the conversation worktree does not exist until the conversation's first write. So the root
/// the conversation rule chose is what decides it, not the id: a call that runs at the session
/// worktree (a read before that first write) is sent with no conversation id, and the jail runs it
/// there instead of in a directory that is not yet created.
fn request_at(
    req: &ExecuteToolRequest,
    root: &Path,
    session_worktree: &Path,
) -> ExecuteToolRequest {
    let mut at_root = req.clone();
    if root == session_worktree {
        at_root.conversation_id.clear();
    }
    at_root
}

/// A tool call this daemon would not run, answered as the failure it is.
///
/// Carried in the response rather than raised, exactly as a tool's own failure is: the agent
/// asked for a tool, and what it needs to read is why it did not happen.
fn refused(reason: String) -> ExecuteToolResponse {
    log::warn!("exec tool: {reason}");
    ExecuteToolResponse {
        result_json: String::new(),
        is_error: true,
        error_message: reason,
        job_id: String::new(),
        job_running: false,
    }
}

/// [`refused`], by a host that was given nothing to run `tool_name` with.
fn refused_without_exec_tools(tool_name: &str) -> ExecuteToolResponse {
    refused(format!(
        "this host has no exec tools installed, so {tool_name} cannot run"
    ))
}

/// What a tool that ran answered, as the RPC carries it.
fn response_of(outcome: ToolOutcome) -> ExecuteToolResponse {
    ExecuteToolResponse {
        result_json: outcome.result_json,
        is_error: outcome.is_error,
        error_message: outcome.error_message,
        job_id: outcome.job_id,
        job_running: outcome.job_running,
    }
}

/// Where one exec tool call of a session this daemon holds is run.
pub(crate) enum ExecToolRoute {
    /// The session's checkout on this host, through the tool engine — every session that did not
    /// ask to be confined.
    HostWorktree,
    /// The session's own jail on this host: a sandboxed `workspace` session
    /// (`docs/ft/daemon/remote-codebase-mode.md` § Workspace tool sandbox).
    Jail(Arc<dyn tddy_daemon_sandbox::api::WorkspaceSandbox>),
    /// Neither, and the call is answered with this as its error. A session recorded as sandboxed
    /// whose jail this daemon does not hold is refused rather than served from the bare host: a
    /// tool that ran unconfined on a session that asked to be confined is the one failure nobody
    /// can see afterwards.
    Refused(String),
}
