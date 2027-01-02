//! `ListExecTools` relayed out of a jail (`#project-home` 5/7).
//!
//! The agent's `tddy-tools` asks, per `tools/list`, which exec tools its session is offered. Inside a
//! jail the only way to the daemon is the runner's relay, so the question arrives here the way
//! `ConversationWorktree` does: with no token to check, because the jail is trusted for exactly the one
//! session it was built for.

use crate::connection_service::daemon_rpc_handler::BoundJailSession;
use prost::Message as _;
use tddy_coding_agent_specs_api::api::{Capability, CodingAgents};
use tddy_host_service_api::api::peer_routing::PeerRouting;
use tddy_rpc::Status;
use tddy_service_interface::proto::exec_tools::{
    ListExecToolsRequest, ListExecToolsResponse, ToolDef,
};
use tddy_tool_engine_api::api::offered_tools::OfferedToolsQuery;
use tddy_tool_engine_api::api::session_tools::SessionTools;
use tddy_tool_engine_api::api::start_session_args::{HostChoice, StartChoices};

/// What `StartSession`'s schema offers on this daemon: every eligible host on `routing`'s roster,
/// every workflow recipe this daemon supports, and every coding agent `agents` starts.
pub fn start_choices(routing: &PeerRouting, agents: &dyn CodingAgents) -> StartChoices {
    StartChoices {
        hosts: routing
            .eligible_daemon_source()
            .list_eligible_daemons()
            .into_iter()
            .map(|daemon| HostChoice {
                daemon_instance_id: daemon.instance_id.0,
                label: daemon.label,
            })
            .collect(),
        recipes: tddy_agent_skills_start_slash::SHIPPED_WORKFLOW_RECIPE_CLI_NAMES
            .iter()
            .map(|recipe| recipe.to_string())
            .collect(),
        // Every PTY agent this daemon starts, from its specs: the session type it is started
        // as, the toggle's label (its `product`), whether a start must name a model, and the
        // permission modes its launch takes.
        agents: agents
            .all()
            .into_iter()
            .filter_map(|spec| {
                let session_type = agents.session_type_of(&spec.id)?.to_string();
                agents.for_session_type(&session_type).map(|_| {
                    tddy_tool_engine_api::api::start_session_args::AgentChoice {
                        session_type,
                        label: spec
                            .agent
                            .product
                            .clone()
                            .unwrap_or_else(|| spec.id.clone()),
                        requires_model: spec.has(Capability::RequiresModel),
                        permission_modes: spec.agent.permission_modes.clone(),
                        routable: !spec.route_support().providers.is_empty(),
                    }
                })
            })
            .collect(),
        // Every session type this daemon's tool files declare, with its label.
        session_types: agents
            .session_types()
            .into_iter()
            .map(
                |declared| tddy_tool_engine_api::api::start_session_args::SessionTypeChoice {
                    session_type: declared.session_type.clone(),
                    label: declared.label.clone(),
                },
            )
            .collect(),
    }
}

/// Serve a `ListExecTools` request relayed out of the jail built for `bound`.
///
/// A request naming any other session is refused (`PermissionDenied`): the runner rewrites every
/// request to its own session, so one that names another did not come through the runner. The role is
/// read from the session's own record under the session directory the daemon resolved for the jail.
/// A project-home session's `StartSession` offers `choices` ([`start_choices`]). A host with no
/// `tools` cannot list them.
pub(crate) fn list_exec_tools_from_jail(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    bound: &BoundJailSession,
    payload: &[u8],
    choices: &StartChoices,
    tools: Option<&SessionTools>,
) -> Result<Vec<u8>, Status> {
    let req = ListExecToolsRequest::decode(payload)
        .map_err(|e| Status::invalid_argument(format!("decode ListExecToolsRequest: {e}")))?;
    if req.session_id != bound.session_id {
        log::warn!(
            "ListExecTools: the jail of session {} named session {:?}; refused",
            bound.session_id,
            req.session_id
        );
        return Err(Status::permission_denied(format!(
            "this jail serves session {}, not {:?}",
            bound.session_id, req.session_id
        )));
    }
    let metadata = tddy_core::read_session_metadata_on(&**fs, &bound.session_dir).map_err(|e| {
        Status::not_found(format!(
            "session {}: cannot read its record to tell which tools it is offered ({e})",
            bound.session_id
        ))
    })?;
    let role = tddy_agent_launch::conversation_spawn::session_tool_role(&metadata);
    let Some(session_tools) = tools else {
        return Err(Status::failed_precondition(
            "this host has no exec tools installed, so it cannot list them",
        ));
    };
    let tools: Vec<ToolDef> = session_tools
        .offered
        .offered_to(OfferedToolsQuery {
            fs,
            role,
            choices,
            sessions_base: bound.sessions_base(),
            session_id: &bound.session_id,
        })
        .map_err(|e| Status::permission_denied(format!("the stack tools are refused: {e}")))?
        .into_iter()
        .map(|tool| ToolDef {
            name: tool.name,
            description: tool.description,
            input_schema_json: tool.input_schema_json,
        })
        .collect();
    Ok(ListExecToolsResponse { tools }.encode_to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection_service::session_tools_double::{Asked, RecordedTools};
    use tddy_core::session_metadata::PROJECT_HOME_ROLE;
    use tddy_tool_engine_api::api::session_tool_role::SessionToolRole;

    fn write_record(session_dir: &std::path::Path, session_id: &str, role: Option<&str>) {
        let metadata = tddy_core::SessionMetadata {
            session_role: role.map(str::to_string),
            ..tddy_session_split::service_util::starting_session_metadata(
                session_id,
                "p-1",
                "workspace",
            )
        };
        tddy_core::write_session_metadata_on(&tddy_fs_testing::DiskFs, session_dir, &metadata)
            .expect("the record is written");
    }

    fn jail_of(session_id: &str, role: Option<&str>) -> (tempfile::TempDir, BoundJailSession) {
        let dir = tempfile::tempdir().expect("a temporary session dir");
        write_record(dir.path(), session_id, role);
        let bound = BoundJailSession {
            session_id: session_id.to_string(),
            session_dir: dir.path().to_path_buf(),
        };
        (dir, bound)
    }

    fn names_answered(
        bound: &BoundJailSession,
        asked_as: &str,
        tools: Option<&SessionTools>,
    ) -> Result<Vec<String>, Status> {
        let request = ListExecToolsRequest {
            session_id: asked_as.to_string(),
            ..Default::default()
        };
        let choices = StartChoices {
            hosts: Vec::new(),
            recipes: Vec::new(),
            agents: Vec::new(),
            session_types: Vec::new(),
        };
        list_exec_tools_from_jail(
            &tddy_fs_testing::disk_fs(),
            bound,
            &request.encode_to_vec(),
            &choices,
            tools,
        )
        .map(|bytes| {
            ListExecToolsResponse::decode(bytes.as_slice())
                .expect("a ListExecToolsResponse")
                .tools
                .into_iter()
                .map(|tool| tool.name)
                .collect()
        })
    }

    #[test]
    fn a_jails_listing_asks_with_the_sessions_role_id_and_sessions_base() {
        // Given a project-home session under `<base>/sessions/home-1`
        let dir = tempfile::tempdir().expect("a temporary data dir");
        let session_dir = dir.path().join("sessions").join("home-1");
        std::fs::create_dir_all(&session_dir).expect("the session directory");
        write_record(&session_dir, "home-1", Some(PROJECT_HOME_ROLE));
        let bound = BoundJailSession {
            session_id: "home-1".to_string(),
            session_dir,
        };
        let recorded = RecordedTools::default();

        // When its jail asks which tools it is offered
        let names =
            names_answered(&bound, "home-1", Some(&recorded.as_session_tools())).expect("answered");

        // Then the port was asked for that session, and its answer is the listing
        assert_eq!(names, vec![RecordedTools::OFFERED.to_string()]);
        assert_eq!(
            recorded.asked(),
            vec![Asked {
                role: SessionToolRole::ProjectHome,
                sessions_base: Some(dir.path().to_path_buf()),
                session_id: "home-1".to_string(),
            }]
        );
    }

    #[test]
    fn a_host_without_exec_tools_cannot_list_them() {
        let (_dir, bound) = jail_of("s-1", None);

        let refused = names_answered(&bound, "s-1", None).expect_err("refused");

        assert_eq!(
            (refused.code, refused.message.as_str()),
            (
                tddy_rpc::Code::FailedPrecondition,
                "this host has no exec tools installed, so it cannot list them"
            )
        );
    }

    #[test]
    fn a_jails_sessions_base_is_the_directory_holding_its_sessions_directory() {
        // Given a jail bound to `<base>/sessions/s-1`
        let base = std::path::Path::new("/data/alice");
        let bound = BoundJailSession {
            session_id: "s-1".to_string(),
            session_dir: base.join("sessions").join("s-1"),
        };

        // When its sessions base is asked
        let answered = bound.sessions_base();

        // Then it is `<base>`
        assert_eq!(answered, Some(base));
    }

    #[test]
    fn a_session_dir_outside_a_sessions_directory_has_no_sessions_base() {
        // Given a jail bound to a directory not under `sessions/`
        let bound = BoundJailSession {
            session_id: "s-1".to_string(),
            session_dir: std::path::PathBuf::from("/data/alice/elsewhere/s-1"),
        };

        // When its sessions base is asked
        let answered = bound.sessions_base();

        // Then there is none
        assert_eq!(answered, None);
    }

    #[test]
    fn a_request_naming_another_session_is_refused() {
        let (_dir, bound) = jail_of("s-1", None);

        let refused = names_answered(&bound, "someone-elses", None).expect_err("refused");

        assert_eq!(refused.code, tddy_rpc::Code::PermissionDenied);
    }
}
