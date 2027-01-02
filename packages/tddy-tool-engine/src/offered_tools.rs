//! The engine behind the [`OfferedTools`] port.

use tddy_changeset_api::api::session_metadata::read_session_metadata_on;
use tddy_tool_engine_api::api::offered_tools::{
    OfferedTools, OfferedToolsQuery, OfferedToolsUnknown,
};
use tddy_tool_engine_contract::ToolDef;
use tddy_tool_engine_session_tools::work_queue_tools::caller_records::{
    with_work_and_group_session_tools_offered_to, with_work_tools_offered_to,
};

use crate::project_home_tools::session_offered_catalog_for;

/// The catalogue of the session's role, with the work tools its queues offer it.
pub struct EngineOfferedTools;

impl OfferedTools for EngineOfferedTools {
    fn offered_to(
        &self,
        query: OfferedToolsQuery<'_>,
    ) -> Result<Vec<ToolDef>, OfferedToolsUnknown> {
        let catalogue = session_offered_catalog_for(query.role, query.choices);
        // The work tools follow the queue alone — the queue reads on this host, and with them the
        // group-session tools a group of one of its queues records this session as
        // (`#pr-groups` 5/5).
        match query.sessions_base {
            Some(sessions_base) => with_work_and_group_session_tools_offered_to(
                query.fs,
                &|fs, dir| read_session_metadata_on(fs, dir).map_err(|e| e.to_string()),
                catalogue,
                sessions_base,
                query.session_id,
            )
            .map_err(|e| OfferedToolsUnknown(e.to_string())),
            None => Ok(with_work_tools_offered_to(catalogue, None)),
        }
    }

    fn project_home_allowed_tools(&self) -> Vec<String> {
        crate::read_only::project_home_allowed_tools()
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use tddy_changeset_fixtures::work_queue_fixtures::a_stack_host;
    use tddy_changeset_format::changeset::{Changeset, WorkItem, WorkQueue};
    use tddy_tool_engine_api::api::session_tool_role::SessionToolRole;
    use tddy_tool_engine_api::api::start_session_args::StartChoices;

    use super::*;

    fn names_offered(
        role: SessionToolRole,
        sessions_base: Option<&Path>,
        session_id: &str,
    ) -> Vec<String> {
        let choices = StartChoices {
            hosts: Vec::new(),
            recipes: Vec::new(),
            agents: Vec::new(),
            session_types: Vec::new(),
        };
        EngineOfferedTools
            .offered_to(OfferedToolsQuery {
                fs: &tddy_fs_testing::disk_fs(),
                role,
                choices: &choices,
                sessions_base,
                session_id,
            })
            .expect("answered")
            .into_iter()
            .map(|tool| tool.name)
            .collect()
    }

    #[test]
    fn a_main_is_pre_approved_the_tool_names_the_engine_lists_for_a_project_home() {
        // When the names are read through the port
        let names = EngineOfferedTools.project_home_allowed_tools();

        // Then they are the engine's list
        assert_eq!(names, crate::read_only::project_home_allowed_tools());
    }

    #[test]
    fn a_project_home_jail_is_answered_its_read_only_tools_and_the_project_home_tools() {
        let names = names_offered(SessionToolRole::ProjectHome, None, "home-1");

        assert!(
            names.contains(&"ListProjectSessions".to_string()),
            "{names:?}"
        );
        assert!(names.contains(&"Read".to_string()), "{names:?}");
        assert!(!names.contains(&"Write".to_string()), "{names:?}");
    }

    #[test]
    fn an_ordinary_jail_is_answered_the_catalog_without_the_project_home_tools() {
        let names = names_offered(SessionToolRole::Ordinary, None, "s-1");

        assert!(names.contains(&"Write".to_string()), "{names:?}");
        assert!(
            !names.contains(&"ListProjectSessions".to_string()),
            "{names:?}"
        );
    }

    #[test]
    fn a_stack_node_jail_is_answered_status_and_read_for_its_stack() {
        // Given an orchestrator whose node n1 is bound to a session that runs in a jail
        let host = a_stack_host(tddy_fs_testing::disk_fs());
        host.orchestrator(
            "orch",
            WorkQueue {
                version: 1,
                nodes: vec![WorkItem {
                    node_id: "n1".to_string(),
                    title: "Store".to_string(),
                    session_id: Some("child".to_string()),
                    ..WorkItem::default()
                }],
                ..Default::default()
            },
        );
        host.session(
            "child",
            Changeset {
                orchestrator_session_id: Some("orch".to_string()),
                ..Changeset::default()
            },
        );

        // When the jail asks which tools its session is offered
        let names = names_offered(SessionToolRole::Ordinary, Some(host.base()), "child");

        // Then its stack tools are the reads and its own item's report
        let work_queue_tools: Vec<&str> = names
            .iter()
            .map(String::as_str)
            .filter(|name| tddy_tool_engine_session_tools::work_queue_tools::is_stack_tool(name))
            .collect();
        assert_eq!(
            work_queue_tools,
            vec![
                "work_queue_status",
                "work_pr_read",
                "work_item_list_files",
                "work_group_status",
                "work_item_report"
            ]
        );
    }
}
