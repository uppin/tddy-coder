//! Resume of a sandboxed CLI coding agent session (`opencode-cli`, `muse-cli`): its jail is relaunched
//! from its spec through [`LaunchSessions::launch_jailed`], rendered with `resume` (the agent continues
//! its worktree's session with `--continue`), on the provider route its start recorded and re-resolved
//! from the owner's vault as it stands now. A sandboxed session never resumes on the host's PTY.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tddy_git_exec_contract::GitProgram;

use tddy_core::provider_route::HarnessRoute;
use tddy_core::{write_session_metadata_on, SessionAgentRecord, SessionMetadata};
use tddy_rpc::{Response, Status};
use tddy_service_interface::proto::session::{ResumeSessionRequest, ResumeSessionResponse};
use tddy_session_agents::agent_roster;
use tddy_workflow_recipes_api::api::recipe_resolver::WorkflowRecipes;

use crate::cli_agent_steps::conversation::ConversationStart;
use crate::cli_agent_steps::conversation::{resumed_or_adopted_conversation, session_user_shell};
use crate::cli_harness_jail::{
    agent_tddy_tools, jail_route_config_env, require_jail_route, CliJail, JailWiring,
};
use crate::cursor_from_spec::node_launcher_of_on;
use crate::effort_launch::effort_launch;
use crate::harness_from_spec::{
    harness_template_params, resolve_session_agent_for_user, CliSessionAgent, CliSessionType,
    HarnessLaunch,
};
use crate::launch_ports::LaunchSessions;
use crate::relaunch_jail_dirs::{prepare_relaunch_dirs, refresh_relaunch_context_dir};
use crate::session_acting_identity::SessionIdentity;
use crate::session_provider_route::resume_route;
use crate::svc_start_sandboxed_claude_cli_session::{JailDirs, JailSession};
use crate::usage_context::UsageSubject;

/// What relaunching a sandboxed CLI session's jail is built from: the session, and the route and
/// identity its resume re-resolved.
struct CliHarnessRelaunch<'a> {
    session_agent: &'a CliSessionAgent,
    session_id: &'a str,
    project_id: &'a str,
    session_token: &'a str,
    session_dir: &'a Path,
    worktree_path: &'a Path,
    agents: &'a [SessionAgentRecord],
    /// The provider route the resume re-resolved; `None` for the agent's own setup.
    route: Option<HarnessRoute>,
    /// The project's account identity the relayed host-side commands run under, resolved from the
    /// session's own start token.
    identity: SessionIdentity,
    os_user: &'a str,
    /// The recipe the session's record names: its managed workflow is re-wired, resuming at the
    /// goal persisted in `changeset.yaml`.
    managed_recipe: Option<Arc<dyn tddy_core::workflow::recipe::WorkflowRecipe>>,
    /// The record the start wrote: the conversation the resume continues, and its recorded model.
    metadata: &'a SessionMetadata,
}

/// The workflow recipe the session's record names, resolved; `None` for an unmanaged session.
fn recorded_managed_recipe(
    git: &GitProgram,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    host_git: Arc<dyn tddy_git_api::api::HostGit>,
    recipes: impl FnOnce() -> Result<Arc<dyn WorkflowRecipes>, Status>,
    metadata: &SessionMetadata,
) -> Result<Option<Arc<dyn tddy_core::workflow::recipe::WorkflowRecipe>>, Status> {
    let Some(name) = metadata
        .recipe
        .as_deref()
        .filter(|name| !name.trim().is_empty())
    else {
        return Ok(None);
    };
    recipes()?
        .recipe_of(git, host_git, name, fs.clone())
        .map(Some)
        .map_err(Status::invalid_argument)
}

impl LaunchSessions {
    /// Stop what the run being resumed left: its main jail — or, when this daemon holds none, the
    /// runner `recorded_pid` names — and the jails of its shell tabs, which the roster restore replaces
    /// with new ones. Returns once the runners have had a moment to exit.
    async fn stop_previous_run(&self, session_id: &str, recorded_pid: Option<u32>) {
        if let Some(state) = self.sandbox_manager.remove(session_id).await {
            state.stop();
        } else if let Some(pid) = recorded_pid {
            tddy_daemon_sandbox::sandbox_session::terminate_sandbox_process(pid);
        }
        self.tab_jails.stop_session(session_id).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
    }

    /// Handle `ResumeSession` for a sandboxed CLI coding agent session.
    pub(crate) async fn resume_sandboxed_cli_harness(
        &self,
        kind: CliSessionType,
        os_user: &str,
        req: &ResumeSessionRequest,
        session_dir: &Path,
        metadata: SessionMetadata,
    ) -> Result<Response<ResumeSessionResponse>, Status> {
        // A locked vault is asked for once, up front, so the resume resolves its account against
        // an open one (`#vault-prompt` 5/5).
        self.settle_vault_before_resume(&req.session_token, &req.session_id)
            .await?;
        // Resolved before the running jail is stopped: a resume the host cannot launch leaves it running.
        let session_agent =
            resolve_session_agent_for_user(&self.fs, &self.coding_agents, kind.clone(), os_user)
                .await?;
        self.stop_previous_run(&req.session_id, metadata.pid).await;

        let worktree_path = metadata
            .repo_path
            .as_ref()
            .map(PathBuf::from)
            .ok_or_else(|| Status::internal("sandbox session missing repo_path in metadata"))?;
        // The account the start recorded, re-resolved from the owner's vault as it stands now: a
        // removed account refuses the resume rather than running it on the vendor.
        let route = require_jail_route(
            kind.name,
            &session_agent.agent.spec,
            resume_route(
                &*self.fs,
                &self.host.session_account_access(&req.session_token),
                (&kind.route).into(),
                session_dir,
            )?,
        )?;
        let identity = self.host.session_identity(
            os_user,
            &req.session_id,
            &metadata.project_id,
            &req.session_token,
        );
        // A recipe in the record marks a managed session; its workflow is re-wired on resume.
        let managed_recipe = recorded_managed_recipe(
            &self.git_program()?,
            &self.fs,
            self.host_git()?,
            || self.workflow_recipes(),
            &metadata,
        )?;

        let (pid, adopted_chat) = self
            .relaunch_sandboxed_cli_harness(CliHarnessRelaunch {
                session_agent: &session_agent,
                session_id: &req.session_id,
                project_id: &metadata.project_id,
                session_token: &req.session_token,
                session_dir,
                worktree_path: &worktree_path,
                agents: &metadata.agents,
                route,
                identity,
                os_user,
                managed_recipe,
                metadata: &metadata,
            })
            .await?;

        let updated = SessionMetadata {
            updated_at: chrono::Utc::now().to_rfc3339(),
            status: "active".to_string(),
            pid: Some(pid),
            cursor_chat_id: adopted_chat.or(metadata.cursor_chat_id.clone()),
            ..metadata
        };
        write_session_metadata_on(&*self.fs, session_dir, &updated)
            .map_err(|e| Status::internal(format!("failed to update session metadata: {e}")))?;

        Ok(Response::new(ResumeSessionResponse {
            session_id: req.session_id.clone(),
            restored_tabs: self
                .restore_roster_on_resume(os_user, req, session_dir, &worktree_path)
                .await,
            ..Default::default()
        }))
    }

    /// Launch the agent in resume mode in the session's jail and return the runner's pid.
    async fn relaunch_sandboxed_cli_harness(
        &self,
        relaunch: CliHarnessRelaunch<'_>,
    ) -> Result<(u32, Option<String>), Status> {
        let CliHarnessRelaunch {
            session_agent,
            session_id,
            project_id,
            session_token,
            session_dir,
            worktree_path,
            agents,
            route,
            identity,
            os_user,
            managed_recipe,
            metadata,
        } = relaunch;

        // The readiness gate a start applies: a resumed subagent is only as usable as a fresh one if
        // its endpoint is awake before the jail comes back up. No fallback — the jail is not relaunched
        // when warm-up fails.
        let specialized_defs = self
            .agent_roster
            .resolve_specialized_agent_defs(&agent_roster::roster_agent_ids(agents))
            .await?;
        self.agent_warmup
            .warm_up_agents(
                &specialized_defs,
                &tddy_daemon_kernel::config::agent_warmup_options(&self.config),
            )
            .await
            .map_err(|e| Status::failed_precondition(e.to_string()))?;

        let (sandbox_root, egress_dir, scratch_dir, scratch_tmp, context_dir) =
            prepare_relaunch_dirs(&*self.fs, session_dir)?;
        refresh_relaunch_context_dir(
            &self.git_program()?,
            &*self.fs,
            &*self.sandbox_ports.context_dirs,
            worktree_path,
            agents,
            &context_dir,
            crate::jail_session_files::ServedContext {
                globs: &self.session_files.context_globs(
                    self.coding_agents
                        .agents()
                        .get(session_agent.kind.name)
                        .map(|spec| spec.agent.context_globs.as_slice()),
                ),
                guidance_files: self
                    .coding_agents
                    .agents()
                    .get(session_agent.kind.name)
                    .map(|spec| spec.agent.instructions.files.as_slice())
                    .unwrap_or(&[]),
            },
        )?;

        // Re-wire the managed workflow of a managed session: the controller resumes at the goal
        // persisted in changeset.yaml, its prompt goes into the jail-visible context directory, and
        // the host-side env the relayed `tddy-tools transition` runs with carries `TDDY_SOCKET`.
        let tddy_tools_path = agent_tddy_tools(&session_agent.agent)?;
        let (managed, system_prompt_file, session_env) = self.relaunch_managed_workflow(
            session_id,
            session_dir,
            worktree_path,
            managed_recipe,
            &context_dir,
            &tddy_tools_path,
            os_user,
            identity,
        )?;

        // The daemon's environment for the session, as its start gave it — but for the semantic index,
        // which a resume does not rebuild: `SemanticSearch` stays withdrawn.
        let mut env: BTreeMap<String, String> = BTreeMap::new();
        if !specialized_defs.is_empty() {
            env.extend(self.specialized_subagent_env(&specialized_defs)?);
        }
        env.extend(self.jail_daemon_identity_env());
        env.extend(self.lsp_tools_env(worktree_path));
        env.extend(self.restructure_tools_env());
        env.extend(jail_route_config_env(
            &session_agent.agent.spec,
            route.as_ref(),
            &scratch_dir,
        ));

        // A resume continues the agent's own conversation (the spec's `resume` branch): its session
        // id or minted chat, which re-binds the recorded model, or its worktree. The route's
        // arguments belong to the start.
        let as_user = session_user_shell(&self.fs, os_user);
        let conversation = resumed_or_adopted_conversation(
            ConversationStart {
                spec: &session_agent.agent.spec,
                binary: &session_agent.agent.tool.binary,
                env_base: &session_agent.agent.env_base,
                worktree: worktree_path,
                env: &[],
                session_id,
                target: None,
                as_user: as_user.as_deref(),
            },
            metadata,
        )
        .await?;
        let launcher = node_launcher_of_on(&*self.fs, &session_agent.agent.tool.binary);
        let params = harness_template_params(&conversation.bound(HarnessLaunch {
            model: metadata.model.as_deref().unwrap_or_default(),
            resume: true,
            node_launcher: launcher.as_ref(),
            ..HarnessLaunch::default()
        }));
        let jail = JailSession {
            session_id,
            project_id,
            session_token,
            session_dir,
            worktree_path,
        };
        let dirs = JailDirs {
            sandbox_root,
            egress_dir,
            scratch_dir,
            scratch_tmp,
            context_dir,
        };
        let pid = self
            .launch_jailed_cli_agent(CliJail {
                session_agent,
                jail: &jail,
                dirs: &dirs,
                params,
                route_args: Vec::new(),
                // The level the start recorded, carried as the start carried it.
                effort: effort_launch(
                    &session_agent.agent.spec,
                    metadata.effort.as_deref().unwrap_or_default(),
                ),
                env,
                session_env,
                route,
                wiring: JailWiring {
                    agents,
                    managed,
                    system_prompt_file,
                    managed_codebase: false,
                    passthrough_args: Vec::new(),
                    role: "",
                },
                usage: UsageSubject::new(
                    conversation.usage_id(),
                    metadata.model.as_deref().unwrap_or_default(),
                ),
            })
            .await?;
        Ok((pid, conversation.recorded_chat_id().map(str::to_string)))
    }
}

#[cfg(test)]
mod legacy_stack_recipe_tests {
    //! `#workqueue` 1/14: a session recorded with the removed `pr-stack` recipe (or an alias) no
    //! longer resumes; the refusal names the recipe so the operator knows why.

    use super::recorded_managed_recipe;
    use std::sync::Arc;
    use tddy_core::SessionMetadata;
    use tddy_workflow_recipes_api::api::recipe_resolver::WorkflowRecipes;

    /// Recipes that know no name, and say which one they were asked for.
    struct NoRecipes;

    impl WorkflowRecipes for NoRecipes {
        fn recipe_of(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _plumbing: Arc<dyn tddy_git_api::api::GitPlumbing>,
            recipe_name: &str,
            _fs: Arc<dyn tddy_fs_contract::Fs>,
        ) -> Result<Arc<dyn tddy_core::workflow::recipe::WorkflowRecipe>, String> {
            Err(format!("unknown workflow recipe {recipe_name:?}"))
        }
    }

    fn a_session_recorded_with_recipe(recipe: &str) -> SessionMetadata {
        SessionMetadata {
            recipe: Some(recipe.to_string()),
            ..tddy_session_split::service_util::starting_session_metadata(
                "0190-legacy",
                "a-project",
                "claude-cli",
            )
        }
    }

    #[test]
    fn resuming_a_session_recorded_with_the_removed_stack_recipe_is_refused_naming_it() {
        for recipe in ["pr-stack", "plan-pr-stack", "orchestrate-pr-stack"] {
            // Given
            let metadata = a_session_recorded_with_recipe(recipe);

            // When
            let resolved = recorded_managed_recipe(
                &tddy_workspace_bins::git_stub::git_program(),
                &tddy_fs_testing::disk_fs(),
                tddy_git_testing::no_host_git(),
                || Ok(Arc::new(NoRecipes)),
                &metadata,
            )
            .map(|_| ());

            // Then
            let refusal = resolved
                .err()
                .unwrap_or_else(|| panic!("a session recorded with {recipe:?} still resumes"));
            assert!(
                refusal.message.contains(recipe),
                "the refusal names {recipe:?}: {}",
                refusal.message
            );
        }
    }
}
