//! tddy-coder library — shared by the tddy-coder (package `tddy-coder-cli`) and tddy-demo binaries.

pub mod acp_agent;
pub mod acp_from_spec;
pub mod acp_host;
pub mod agent_registry_cli;
mod codex_binaries;
pub mod config;
pub mod conversation_spawn_relay;
pub mod headless_from_spec;
mod livekit_terminal;
pub mod local_tui;
pub mod mapping;
pub mod participant_host;
pub mod plain;
mod provider_route_arg;
pub mod recipe;
pub mod remote;
pub mod rpc_surfaces;
pub mod run;
pub mod session_build_server;
pub mod session_participant;
pub mod spec_backend_build;
pub mod tool_host_wiring;
mod tty;
pub mod web_server;
mod workflow_host;

pub use config::{load_config, merge_config_into_args};
pub use local_tui::{LocalTui, LocalTuiSession};
pub use recipe::{
    default_unspecified_workflow_recipe_cli_name, resolve_workflow_recipe_from_cli_name, RunGit,
    WorkflowRecipeResolver,
};
pub use run::{
    merge_session_coder_config_for_resume, run_main, run_with_args, Args, CoderArgs, DemoArgs,
    RunEngines, SpecializedAgentPorts,
};
pub use session_build_server::{BuildServerSession, SessionBuildServer};
pub use spec_backend_build::SpecializedBackendFactory;
pub use tddy_core::{
    ActivityEntry, ActivityKind, AppMode, Presenter, PresenterState, PresenterView, SharedBackend,
    UserIntent,
};
