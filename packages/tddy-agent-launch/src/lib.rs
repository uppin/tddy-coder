//! Agent session launch, split out of `tddy-session-lifecycle` by `#carve` 21/21.

#![allow(unexpected_cfgs)]

#[cfg(not(tddy_bazel_api))]
pub(crate) use tddy_metrics::api as metrics_api;
#[cfg(tddy_bazel_api)]
pub(crate) use tddy_metrics_api::api as metrics_api;
pub mod agent_session_home;
pub mod agent_token_renewal;
pub mod back_channel;
pub mod chat;
pub mod claude_cli_spawn;
pub mod claude_cli_spawn_steps;
pub mod claude_cli_tmux;
mod cli_agent_steps;
/// The conversation a session's agent is in now (`#orchestrators` 6/11).
pub use cli_agent_steps::conversation::current_conversation_id;
pub mod cli_branch_starts;
pub mod cli_harness_tmux;
mod cli_resume_token;
pub mod cli_route_launch;
mod cli_session_pointer;
mod cli_session_worktree;
mod clone_backend;
mod clone_planner;
pub mod clone_ssh_env;
mod clone_stopper;
pub mod coder_target;
pub mod conversation_spawn;
pub mod conversation_spawn_handler;
pub mod conversation_start;
pub mod conversation_worktree_op;
pub mod cursor_cli_spawn;
pub mod cursor_from_spec;
mod effort_launch;
pub mod family_proto_bridge;
pub mod harness_from_spec;
pub mod harness_profile_request;
pub mod harness_profile_start;
pub mod hooks_and_urls;
pub mod host_coding_agents;
pub mod host_session_socket;
pub mod jail_env_builders;
pub mod jail_launch;
pub mod jail_launch_steps;
pub mod jail_relaunch;
pub mod jail_session_files;
pub mod launch_manifest;
pub mod launch_ports;
pub mod managed_launch;
pub mod notify_env;
mod opencode_cli_spawn;
mod session_hooks_worktree;
pub mod target_messages;
pub use opencode_cli_spawn::restore_tabs;
pub mod follow_pacing;
pub mod log_follower;
pub mod operator_start;
mod orchestrator_start;
mod peer_session_listing;
pub mod placement;
pub mod project_cloner;
pub(crate) mod project_home_launch;
mod project_home_start_spec;
mod provider_account_lookup;
pub mod relaunch_jail_dirs;
pub mod relaunch_jail_steps;
pub mod remote_agent_launch;
mod remote_attachments;
mod remote_hook_answer;
mod remote_hook_delivery;
pub mod remote_hook_follower;
mod remote_hook_message;
mod remote_hook_report;
pub mod session_acting_identity;
pub mod session_coordinate_handlers;
pub mod session_git;
pub mod session_list_feed;
pub mod session_list_feed_ports;
pub mod session_list_starts;
pub mod session_pointer_sweep;
pub mod session_provider_route;
pub mod session_ssh_key;
pub mod session_start_dismiss;
pub mod session_vault_settle;
pub mod shim_install;
pub mod slot_files_over_shell;
pub mod spec_launch;
pub mod split_session_pointers;
mod start_cut_branch;
pub mod start_deadline;
pub mod start_keepalive;
pub mod start_key_unlock;
// The start's credential vault gate (#vault-prompt 3/5).
pub mod start_request_checks;
mod start_task;
pub mod start_task_log;
pub mod start_vault_unlock;
pub mod stop_target;
pub mod supervised_start_checks;
pub mod svc_ensure_project_available_for_start;
pub mod svc_ensure_project_home;
pub mod svc_index_workspace_worktree;
pub mod svc_pr_status_for_caller;
pub mod svc_relaunch_sandboxed_runner;
pub mod svc_rename_session;
pub mod svc_resume_claude_cli_session;
pub mod svc_resume_sandboxed_cli_harness_session;
pub mod svc_resume_session;
pub mod svc_signal_delete_session;
pub mod svc_start_claude_cli_session;
pub mod svc_start_sandboxed_claude_cli_session;
pub mod svc_start_sandboxed_cli_harness_session;
pub mod svc_start_session_core;
pub mod tab_jail_agent;
pub mod tab_jail_launch;
pub mod tab_target_shell;
pub mod target_connection_key;
pub mod target_shells;
pub mod target_ssh_key;
mod target_start_agent;
pub mod target_trust;
pub mod terminate_capture;
pub mod terminate_task;
mod tmux_agent_end;
pub mod tmux_main_roster;
pub mod tool_process_tab;
pub mod tool_session_route;
pub mod tool_session_spawn;
pub mod tool_spawn_plan;
pub mod transcript_follower;
pub mod usage_context;
pub mod work_item_start_files;
pub mod work_queue_parent;
pub mod workspace_branch_start;
pub mod worktree_source;

mod workspace_placement;

mod cli_harness_jail;
#[cfg(test)]
mod cli_route_launch_tests;
#[cfg(test)]
mod conversation_spawn_wiring_tests;
#[cfg(test)]
mod default_route_tests;
mod facilitation;
#[cfg(test)]
mod harness_profile_request_tests;
#[cfg(test)]
mod harness_profile_start_tests;
#[cfg(test)]
mod host_session_socket_tests;
#[cfg(test)]
mod notify_env_unit_tests;
#[cfg(test)]
mod operator_start_unit_tests;
#[cfg(test)]
mod provider_account_lookup_tests;
#[cfg(test)]
mod session_acting_identity_tests;
#[cfg(test)]
mod session_provider_route_tests;
#[cfg(test)]
mod start_request_checks_unit_tests;
pub mod supervised_signal;
mod svc_signal_session;
#[cfg(test)]
mod tab_jail_launch_tests;
#[cfg(test)]
mod tool_session_route_tests;

#[cfg(test)]
mod codebase_connection_guidance_tests;
use tddy_ssh_key::login_run;
pub use tddy_ssh_key::{key_settle, target_git_key};
mod session_list_feed_task;
