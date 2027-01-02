//! The engines this binary hands a run: which implementation stands behind each port of
//! [`tddy_coder::RunEngines`]. Composition only.

use std::sync::Arc;

use tddy_coder::{BuildServerSession, RunEngines, RunGit, SessionBuildServer};
use tddy_coding_agent_specs::agent_files::SpecAgentFiles;
use tddy_coding_agent_specs::api::agent_files::AgentFiles;

/// The git and the recipes a run of this binary works with, over the resolved `program`.
pub fn wire_git(program: tddy_git_exec::GitProgram) -> RunGit {
    RunGit {
        program,
        plumbing: Arc::new(tddy_git::GitCli),
        recipes: Arc::new(tddy_workflow_recipes::recipe_resolve::RecipeManifests {
            worktrees: tddy_core::git_session_worktree_setup,
        }),
        reports: Arc::new(tddy_workflow_recipes::goal_reports::ParsedGoalReports),
    }
}

/// What reads the coding-agent files of a run of this binary.
pub fn wire_agent_files() -> Arc<dyn AgentFiles> {
    Arc::new(SpecAgentFiles::new(
        Arc::new(tddy_core::adapters::AdapterRegistry::builtin()),
        Arc::new(tddy_core::adapters::LaunchAdapters::builtin()),
    ))
}

/// The engines a run of this binary works with, over `fs`. Registers the relayed build executor and
/// the session catalogs' build provider, both over the one build engine.
pub fn wire_engines(fs: Arc<dyn tddy_fs::Fs>) -> RunEngines {
    let tasks_factory: Arc<dyn tddy_task::TasksFactory> = Arc::new(tddy_task::TaskRegistryFactory);
    let action_runtime = Arc::new(tddy_actions::ProcessRuntime);
    let tool_host = Arc::new(tddy_actions::tool::ProcessToolHost::new(fs.clone()));
    let build_engine = Arc::new(tddy_build::TddyBuildEngine::plain(
        fs.clone(),
        Arc::new(tddy_task::TaskRegistryFactory),
        action_runtime.clone(),
        tool_host.clone(),
    ));
    let plugins = Arc::new(tddy_build_plugins::plugin_registry());
    crate::build_executor::register(build_engine.clone());
    tddy_session_catalog::register_build_catalog_provider(tddy_bsp::build_catalog_provider(
        build_engine.clone(),
        plugins.clone(),
    ));
    let catalogs = Arc::new(tddy_session_catalog::SqliteSessionCatalogs);
    let surfaces = Arc::new(crate::ServiceSurfaces::new(fs.clone()));
    let local_tui = Arc::new(crate::TerminalLocalTui::new(fs.clone()));
    let build_server = Arc::new(BspBuildServer {
        actions: Arc::new(tddy_core::session_actions::FsActionSummaryLister::new(
            fs.clone(),
        )),
        fs,
        engine: build_engine,
        plugins,
        tasks: tasks_factory.clone(),
        catalogs: catalogs.clone(),
    });
    RunEngines {
        tasks_factory,
        action_runtime,
        tool_host,
        exec_tools: Arc::new(tddy_tool_engine::EngineExecTools),
        pty: Arc::new(tddy_pty::NativePtySpawner),
        catalogs,
        build_server,
        surfaces,
        local_tui,
        agent_files: wire_agent_files(),
    }
}

/// [`SessionBuildServer`] over `tddy-bsp`.
struct BspBuildServer {
    fs: Arc<dyn tddy_fs::Fs>,
    engine: Arc<tddy_build::TddyBuildEngine>,
    plugins: Arc<tddy_build::PluginRegistry>,
    tasks: Arc<dyn tddy_task::TasksFactory>,
    catalogs: Arc<tddy_session_catalog::SqliteSessionCatalogs>,
    actions: Arc<tddy_core::session_actions::FsActionSummaryLister>,
}

impl SessionBuildServer for BspBuildServer {
    fn service_entry(&self, session: BuildServerSession) -> tddy_rpc::ServiceEntry {
        tddy_rpc::ServiceEntry {
            name: tddy_service::BspServiceServer::<tddy_bsp::BspServiceImpl>::NAME,
            service: Arc::new(tddy_service::BspServiceServer::new(
                tddy_bsp::BspServiceImpl::new(tddy_bsp::BspServiceDeps {
                    fs: self.fs.clone(),
                    engine: self.engine.clone(),
                    registry: self.plugins.clone(),
                    session_dir: session.session_dir,
                    repo_root: session.repo_root,
                    tddy_data_dir: session.tddy_data_dir,
                    tasks: self.tasks.clone(),
                    catalogs: self.catalogs.clone(),
                    actions: self.actions.clone(),
                }),
            )) as Arc<dyn tddy_rpc::RpcService>,
        }
    }
}
