//! Which exec tools a session's agent is advertised (`#project-home` 5/7).
//!
//! The exec catalog is merged into the tool router once, at construction, so every tool the daemon can
//! run is callable by name. What `tools/list` reports is filtered per call: a tool in the exec catalog
//! is advertised only when the daemon admits it for this session. A tool outside the exec catalog is
//! not this module's concern and is always advertised.
//!
//! The daemon's answer is the single source. It is the set `ListExecTools` returns for the session, and
//! for a project-home session that is its read-only tools and the project-home tools.
//!
//! A failed ask is a refusal: `tools/list` returns an error that names the failure, and no exec tool is
//! offered. There is no catalog of this crate's own to fall back to.
//!
//! Every transport asks: the daemon's HTTP relay and unix socket, the sandbox socket (the runner relays
//! the question to the host daemon) and LiveKit (the remote daemon's `ExecToolService`). With no transport
//! configured there is no daemon to ask, and no exec tool is registered to admit.

use std::collections::HashSet;

use tddy_session_tool_client_api::api::SessionExecToolAnswer;
use tddy_tool_engine_api::api::agent_tools::AgentToolDefs;
use tddy_tool_engine_api::api::catalog::tool_catalog;
use tddy_tool_engine_contract::ToolDef;

use crate::mcp_primitives::RemoteToolDef;

/// The exec tool names of the static catalog: the daemon-wide set an unscoped caller is given.
pub fn static_exec_tool_names() -> Vec<String> {
    tool_catalog().into_iter().map(|tool| tool.name).collect()
}

/// The exec tool names this session may be offered, from the daemon's answer.
///
/// `Err` carries the reason the exec tools are refused. The caller surfaces it; this does not offer
/// anything in its place.
pub fn admission_from_answer(answer: SessionExecToolAnswer) -> Result<Vec<String>, String> {
    match answer {
        SessionExecToolAnswer::Admitted(names) => Ok(names),
        SessionExecToolAnswer::Failed(reason) => Err(format!(
            "tddy-tools cannot list this session's exec tools: {reason}. No exec tool is offered until \
             the daemon answers."
        )),
        // Nothing is configured to ask, and no exec tool is registered, so there is nothing to admit.
        SessionExecToolAnswer::NoTransport => Ok(Vec::new()),
    }
}

/// The exec tool names this session may be offered, asked of the daemon now (see [`admission_from_answer`]).
pub async fn admitted_exec_tool_names() -> Result<Vec<String>, String> {
    admission_from_answer(
        crate::session_ports::session_tool_client()
            .session_exec_tool_answer()
            .await,
    )
}

/// The exec tools this server can forward: the static catalog and the definitions it was given.
#[derive(Debug)]
pub struct ExecCatalog {
    defs: AgentToolDefs,
    /// Every name in the exec catalog. Built once, since `tools/list` asks it for every tool of
    /// every listing.
    names: HashSet<String>,
}

impl ExecCatalog {
    pub fn new(defs: AgentToolDefs) -> Self {
        let names = static_exec_tool_names()
            .into_iter()
            .chain(
                [&defs.work_queue, &defs.work_group_session, &defs.session]
                    .into_iter()
                    .flatten()
                    .map(|tool| tool.name.clone()),
            )
            .collect();
        Self { defs, names }
    }

    /// The given definitions, as MCP tool definitions. Registered at construction so a call to one
    /// of them dispatches; advertised only to a session the daemon admits them for.
    pub fn given_tool_defs(&self) -> Vec<RemoteToolDef> {
        remote_tool_defs(
            [
                &self.defs.work_queue,
                &self.defs.work_group_session,
                &self.defs.session,
            ]
            .into_iter()
            .flatten(),
        )
    }

    /// The work-queue tools alone.
    pub fn work_queue_tool_defs(&self) -> Vec<RemoteToolDef> {
        remote_tool_defs(&self.defs.work_queue)
    }

    /// Whether `call-tool` forwards `name` to the daemon: a work-queue or a group-session tool.
    pub fn is_forwarded_by_name(&self, name: &str) -> bool {
        [&self.defs.work_queue, &self.defs.work_group_session]
            .into_iter()
            .flatten()
            .any(|tool| tool.name == name)
    }

    /// Whether the tool `name` is advertised, given the exec tool names the daemon admits.
    pub fn is_advertised(&self, name: &str, admitted: &[String]) -> bool {
        // The `Lsp*` tools are also an ordinary session's when its owner signalled a language server
        // (`TDDY_LSP_TOOLS`); an orchestrator is offered them by the daemon's admission instead.
        if tddy_lsp_executor_api::api::lsp_tools::LSP_TOOL_NAMES.contains(&name)
            && tddy_lsp_executor_api::api::lsp_tools::lsp_tools_enabled()
        {
            return true;
        }
        !self.names.contains(name) || admitted.iter().any(|admitted| admitted == name)
    }
}

fn remote_tool_defs<'a>(defs: impl IntoIterator<Item = &'a ToolDef>) -> Vec<RemoteToolDef> {
    defs.into_iter()
        .map(|tool| RemoteToolDef {
            name: tool.name.clone(),
            description: tool.description.clone(),
            input_schema_json: tool.input_schema_json.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A catalog that was given no definitions: the static catalog alone.
    fn a_catalog_given_nothing() -> ExecCatalog {
        ExecCatalog::new(AgentToolDefs::default())
    }

    #[test]
    fn a_failed_ask_refuses_the_exec_tools_and_names_the_failure() {
        // Given the daemon was asked and did not answer usefully
        let answer =
            SessionExecToolAnswer::Failed("ListExecTools did not answer within 10s".into());

        // When the admission is read
        let admission = admission_from_answer(answer);

        // Then it is a refusal naming the failure, and nothing is offered in its place
        let reason = admission.expect_err("a failed ask refuses the exec tools");
        assert!(reason.contains("did not answer within 10s"), "{reason}");
        assert!(reason.contains("No exec tool is offered"), "{reason}");
    }

    #[test]
    fn no_configured_transport_admits_nothing_and_is_not_a_refusal() {
        // Given no session-tool transport: no exec tool is registered, so there is nothing to admit
        let admitted = admission_from_answer(SessionExecToolAnswer::NoTransport)
            .expect("no transport is not a failed ask");

        // Then nothing is admitted, and a tool outside the exec catalog is still advertised
        assert_eq!(admitted, Vec::<String>::new());
        assert!(a_catalog_given_nothing().is_advertised("approval_prompt", &admitted));
        assert!(!a_catalog_given_nothing().is_advertised("Write", &admitted));
    }

    #[test]
    fn a_tool_outside_the_exec_catalog_is_advertised_whatever_the_answer() {
        // Given an answer that admits nothing
        let admitted: Vec<String> = Vec::new();

        // When a tool that is not an exec tool is checked
        // Then it is advertised: this module only shapes the exec catalog
        assert!(a_catalog_given_nothing().is_advertised("approval_prompt", &admitted));
    }
}
