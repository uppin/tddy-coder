use crate::split_ports::SplitSessions;

use crate::svc_spawn_split_agent::split_agent_pty::spawn_split_agent_pty;
use crate::svc_spawn_split_agent::split_agent_pty::SplitAgentPty;

use crate::svc_spawn_split_agent::SplitAgentProcess;
use std::path::Path;
use std::sync::Arc;
use tddy_rpc::Status;
use tddy_service_interface::proto::session::StartSessionRequest;
use tddy_session_activity_api::api::session_records::AnswerWaitRecord;
use uuid::Uuid;

/// What a split agent spawn needs: the launch's session and the pointer it places. A struct, so
/// the spawn keeps its argument count under the lint's.
struct PointerAndSpawn<'a> {
    os_user: &'a str,
    session_id: &'a str,
    model: &'a str,
    context_dir: std::path::PathBuf,
    session_dir: &'a std::path::Path,
    real_tddy_tools: &'a std::path::Path,
    pointer: tddy_core::session_pointer::SessionPointer,
    spec: tddy_coding_agent_specs::CodingAgentSpec,
    argv: Vec<String>,
}

impl SplitSessions {
    pub(super) async fn spawn_split_agent_process(
        &self,
        launch: SplitAgentProcess<'_>,
    ) -> Result<
        (
            String,
            Arc<tddy_cli_sessions::cli_session_manager::pty_handle::PtyHandle>,
        ),
        Status,
    > {
        let SplitAgentProcess {
            os_user,
            session_id,
            req,
            initial_prompt,
            tddy_tools_path,
            remote,
            context_dir,
            extra_args,
            session_dir,
        } = launch;
        let hook_token = Uuid::new_v4().to_string();
        // The agent's hook is told to wait this long, so the daemon holds it for as long: recorded
        // beside `.session.yaml`, where `AwaitQuestionAnswer` reads it. A split agent has no tool
        // file of its own to read the wait from, so it is the specs' default.
        let answer_wait_secs = record_split_answer_wait(&*self.session_records, session_dir)?;
        // The hooks file is the one the split agent's spec's hooks slot renders, written
        // under the context dir the agent runs in.
        self.write_split_hooks(
            os_user,
            session_id,
            tddy_tools_path.clone(),
            &context_dir,
            &hook_token,
            answer_wait_secs,
        )
        .await?;
        // The launch argv is rendered from the split agent's spec — the same template a
        // spec-driven launch renders — with this start's model, session, permission mode and
        // prompt bound.
        let (spec, argv) = self.render_split_argv(session_id, req, &initial_prompt)?;
        let argv = split_argv_with_flags(initial_prompt, extra_args, argv);
        let pointer =
            crate::split_session::split_session_pointer(&remote, &context_dir, session_dir);
        // The agent's `tddy-tools` finds its session through the per-session wrapper on its `PATH`
        // (and through its own registration, `extra_args`): the agent process is given no `TDDY_*`
        // variable. The pointer is removed when the agent exits.
        let handle = self
            .place_pointer_and_spawn(PointerAndSpawn {
                os_user,
                session_id,
                model: req.model.trim(),
                context_dir,
                session_dir,
                real_tddy_tools: &tddy_tools_path,
                pointer,
                spec,
                argv,
            })
            .await?;
        Ok((hook_token, handle))
    }

    async fn write_split_hooks(
        &self,
        os_user: &str,
        session_id: &str,
        tddy_tools_path: std::path::PathBuf,
        context_dir: &std::path::Path,
        hook_token: &str,
        answer_wait_secs: u64,
    ) -> Result<(), Status> {
        let agent_tool_socket = self.agent_tool_socket_of(os_user).await?;
        let hook_params = tddy_core::HookCommandParams {
            tddy_tools_path: &tddy_tools_path.to_string_lossy(),
            daemon_url: &tddy_daemon_kernel_config::daemon_hook_urls::advertise_daemon_url(
                &self.config,
            ),
            session_id,
            os_user,
            hook_token,
            daemon_socket: Some(&agent_tool_socket),
            answer_wait_secs,
            remote_log: None,
            route_env: &[],
            orchestrator_guard: false,
        };
        self.render_and_write_split_hooks_on(&*self.fs, session_id, context_dir, hook_params)?;
        Ok(())
    }

    async fn place_pointer_and_spawn(
        &self,
        launch: PointerAndSpawn<'_>,
    ) -> Result<Arc<tddy_cli_sessions::cli_session_manager::PtyHandle>, Status> {
        let PointerAndSpawn {
            os_user,
            session_id,
            model,
            context_dir,
            session_dir,
            real_tddy_tools,
            pointer,
            spec,
            argv,
        } = launch;
        let session_type = format!("{}-cli", spec.id);
        let on_exit = self
            .session_pointers
            .place(&pointer, session_dir, real_tddy_tools, None)?;
        let pointer_dir = session_dir.to_path_buf();
        let handle = spawn_split_agent_pty(
            &self.cli_manager,
            &spec,
            self.coding_agents.agent_env_base(),
            SplitAgentPty {
                session_id,
                session_type: &session_type,
                context_dir,
                session_tools_bin_dir: session_dir
                    .join(tddy_core::session_pointer::SESSION_TOOLS_BIN_SUBDIR),
                model,
                argv,
                os_user: Some(os_user),
                on_exit,
            },
        )
        .await
        .map_err(|e| {
            // No agent exists whose exit would remove the pointer just placed.
            self.session_pointers.remove(&pointer_dir);
            Status::internal(format!("failed to spawn {session_type}: {e}"))
        })?;
        Ok(handle)
    }

    fn render_and_write_split_hooks_on(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        session_id: &str,
        context_dir: &std::path::Path,
        hook_params: tddy_core::HookCommandParams<'_>,
    ) -> Result<(), Status> {
        match tddy_coding_agent_specs::slots::render(
            &*self.fs,
            &crate::agent_argv::split_agent_spec(&self.coding_agents)?,
            &tddy_coding_agent_specs::slots::SlotInputs {
                workdir: context_dir.to_owned(),
                scratch_dir: context_dir.to_owned(),
                mcp_server: None,
                allowed_tools: Vec::new(),
                denied_tools: Vec::new(),
                permission_prompt_tool: None,
                preamble: None,
                append_system_prompt_file: None,
                hooks: Some(hook_params),
                home: None,
                session_id: None,
            },
        ) {
            Ok(rendered) => {
                // The hooks file is the one rendered file; it goes where the variant's
                // `hooks_flag` loads it from (`split_hooks_file_in`).
                let path = crate::agent_argv::split_hooks_file_in(context_dir);
                if let Some((_, bytes)) = rendered.files.first() {
                    if let Some(parent) = path.parent() {
                        let _ = fs.create_dir_all(parent);
                    }
                    if let Err(e) = fs.write(&path, bytes) {
                        log::warn!(
                            "session {session_id}: failed to write {} — hooks will not fire: {e}",
                            path.display()
                        );
                    }
                }
            }
            Err(e) => {
                log::warn!("session {session_id}: failed to render its hooks file: {e}");
            }
        }
        Ok(())
    }

    fn render_split_argv(
        &self,
        session_id: &str,
        req: &StartSessionRequest,
        initial_prompt: &str,
    ) -> Result<(tddy_coding_agent_specs::CodingAgentSpec, Vec<String>), Status> {
        let spec = crate::agent_argv::split_agent_spec(&self.coding_agents)?;
        let argv = tddy_coding_agent_specs::render_run_argv(
            &spec,
            std::path::Path::new(&(self.agent_binary)(&spec.id)?),
            &[
                ("session_id", session_id),
                ("chat_id", session_id),
                ("model", req.model.trim()),
                ("permission_mode", req.permission_mode.trim()),
                ("prompt", initial_prompt.trim()),
            ],
            if req.dangerously_skip_permissions {
                &["dangerously_skip_permissions"][..]
            } else {
                &[][..]
            },
        )
        .map_err(|e| Status::internal(format!("rendering the split agent's argv: {e}")))?;
        Ok((spec, argv))
    }
}

fn record_split_answer_wait(
    answer_waits: &dyn AnswerWaitRecord,
    session_dir: &Path,
) -> Result<u64, Status> {
    let answer_wait_secs = tddy_coding_agent_specs::DEFAULT_ANSWER_WAIT_SECS;
    answer_waits
        .record_answer_wait(
            session_dir,
            std::time::Duration::from_secs(answer_wait_secs),
        )
        .map_err(|e| Status::internal(format!("failed to record the answer wait: {e}")))?;
    Ok(answer_wait_secs)
}

fn split_argv_with_flags(
    initial_prompt: String,
    extra_args: Vec<String>,
    argv: Vec<String>,
) -> Vec<String> {
    let argv = tddy_cli_sessions::cli_session_manager::CliSessionManager::with_launch_flags(
        argv,
        Some(initial_prompt.trim()).filter(|p| !p.is_empty()),
        None,
        &extra_args,
    );
    argv
}

#[cfg(test)]
mod answer_wait_tests {
    use super::record_split_answer_wait;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::time::Duration;
    use tddy_session_activity_api::api::session_records::AnswerWaitRecord;

    /// The answer waits recorded, kept in memory.
    #[derive(Default)]
    struct KeptAnswerWaits(Mutex<Vec<(PathBuf, Duration)>>);

    impl AnswerWaitRecord for KeptAnswerWaits {
        fn record_answer_wait(&self, session_dir: &Path, wait: Duration) -> std::io::Result<()> {
            self.0
                .lock()
                .expect("the kept waits are not poisoned")
                .push((session_dir.to_path_buf(), wait));
            Ok(())
        }
    }

    #[test]
    fn a_split_agents_answer_wait_is_recorded_through_the_hosts_session_records() {
        // Given a host's answer-wait record
        let kept = KeptAnswerWaits::default();

        // When a split agent's answer wait is recorded for its session directory
        let recorded = record_split_answer_wait(&kept, Path::new("/sessions/s1"))
            .map_err(|status| status.message);

        // Then the specs' default wait is what was recorded, and what the hook is told
        let default = tddy_coding_agent_specs::DEFAULT_ANSWER_WAIT_SECS;
        assert_eq!(
            (recorded, kept.0.into_inner().expect("not poisoned")),
            (
                Ok(default),
                vec![(PathBuf::from("/sessions/s1"), Duration::from_secs(default))]
            )
        );
    }
}
