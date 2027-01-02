//! The daemon's RPC-family handlers, one struct per family.
//!
//! Each family's wire protocol was already its own service — `project.proto`, `catalog.proto`,
//! `exec_tools.proto`, `work_queue.proto` — served through a `*ServiceImpl<H>` generic over its
//! handler. What was not decomposed was the handler: every family was an `impl` on the one
//! `DaemonSessionHost`, reading any of its 31 fields. Here each family is a struct holding only the
//! fields it uses, built from the host by `from_host` and sharing the host's state through the same
//! `Arc`s rather than copies of it.
//!
//! No handler holds the host. The lifecycle crate reaches these handlers only through its own
//! `DaemonRpcFamilies` port, which the composition root fills.

// The interface: the `tddy_daemon_rpc_api` crate, built from the `api/` directory beside this
// file; the implementation depends on it and re-exports it.
pub use tddy_daemon_rpc_api::api;

pub mod catalog;
pub mod catalog_entry;
pub mod catalog_service;
pub mod code_navigation;
mod code_session;
pub mod exec_tool;
pub mod exec_tool_entry;
pub mod exec_tool_service;
pub mod families;
pub mod project;
pub mod test_util;
pub mod work_queue;

pub use catalog::CatalogRpcHandler;
pub use catalog_service::CatalogServiceImpl;
pub use exec_tool::ExecToolRpcHandler;
pub use exec_tool_entry::build_exec_tool_entry;
pub use exec_tool_service::{ExecToolHandler, ExecToolServiceImpl};
pub use families::RpcHandlers;
pub use project::{build_project_entry, ProjectRpcHandler, ProjectServiceImpl};
pub use work_queue::{WorkQueueRpcHandler, WorkQueueServiceImpl};

/// The git `git` answers, or why it cannot be resolved, as the RPC families report it.
pub(crate) fn resolved_git(
    git: &tddy_git_exec_contract::GitResolver,
) -> Result<tddy_git_exec_contract::GitProgram, tddy_rpc::Status> {
    git().map_err(|e| tddy_rpc::Status::internal(e.to_string()))
}

/// The `gh` on the `PATH` a spawned child runs with, run as this daemon forks it: what a session's
/// account access asks when no supervisor brokers it.
pub(crate) fn forked_gh(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
) -> tddy_host_service::GithubCli {
    tddy_host_service::GithubCli::on_spawn_child_path(
        std::sync::Arc::clone(fs),
        std::sync::Arc::new(tddy_spawn::brokered_user_runner::BackendUserRunner::new(
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            std::sync::Arc::clone(fs),
        )),
    )
}

/// The git operations a host was given, if it was given any.
pub(crate) type HostGitSlot = Option<std::sync::Arc<dyn tddy_git_api::api::HostGit>>;

/// The git operations in `slot`, or the refusal of a host that was given none.
pub(crate) fn installed_host_git(
    slot: &HostGitSlot,
) -> Result<std::sync::Arc<dyn tddy_git_api::api::HostGit>, tddy_rpc::Status> {
    slot.clone()
        .ok_or_else(tddy_session_lifecycle::connection_service::service_util::no_git_operations)
}

#[cfg(test)]
mod unbundle_exec_tool_entry_tests;
