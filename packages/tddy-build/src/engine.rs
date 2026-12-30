//! The real [`BuildEngine`]: the implementation's face to the port.
//!
//! The wiring that runs builds constructs the engine — `plain` for the unconfined,
//! built-in-tools default (what [`service::build_json`] serves), `with_tools` for a run
//! whose tools carry the `<tddyhome>/tools` overrides and a hermetic [`ActionSandbox`] —
//! and injects it into its callers. Everything else here is the free function it delegates
//! to.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;
use tddy_actions_api::api::ActionRuntime;
use tddy_actions_contract::ToolHost;
use tddy_actions_tools::ToolRegistry;
use tddy_fs_contract::Fs;
use tddy_task_api::api::TasksFactory;

use crate::api::{
    BuildEngine, BuildError, BuildListQuery, BuildMode, BuildRequest, BuildTargetLister,
};
use crate::discovery::discover_build_manifests_on;
use crate::executor::{execute_target_with_tools, BuildTools, ExecuteOptions};
use crate::graph::BuildGraph;
use crate::lower::lower_target;
use crate::manifest::{BuildManifest, BuildTarget};
use crate::plugin::PluginRegistry;
use crate::proto::BuildAction;

/// The build engine behind the port: a filesystem, the source of each action's task
/// registry, and — when the wiring resolved them — the tools a build resolves `tool_dep_ids` against and runs hermetic actions through.
pub struct TddyBuildEngine {
    fs: Arc<dyn Fs>,
    tasks: Arc<dyn TasksFactory>,
    runtime: Arc<dyn ActionRuntime>,
    host: Arc<dyn ToolHost>,
    tools: Option<BuildTools>,
}

impl TddyBuildEngine {
    /// The unconfined default: the built-in tools resolved against `host`, no sandbox — the
    /// engine [`service::build_json`] serves. Every action runs as a plain process, spawned by
    /// `runtime`.
    pub fn plain(
        fs: Arc<dyn Fs>,
        tasks: Arc<dyn TasksFactory>,
        runtime: Arc<dyn ActionRuntime>,
        host: Arc<dyn ToolHost>,
    ) -> Self {
        Self {
            fs,
            tasks,
            runtime,
            host,
            tools: None,
        }
    }

    /// The engine over `tools`: the binary's `<tddyhome>/tools` overrides and hermetic
    /// sandbox, resolved and constructed by the wiring that owns the build.
    pub fn with_tools(
        fs: Arc<dyn Fs>,
        tasks: Arc<dyn TasksFactory>,
        runtime: Arc<dyn ActionRuntime>,
        tools: BuildTools,
    ) -> Self {
        Self {
            fs,
            tasks,
            runtime,
            host: Arc::clone(&tools.host),
            tools: Some(tools),
        }
    }

    /// The filesystem the engine's builds and listings go through.
    pub fn fs(&self) -> &Arc<dyn Fs> {
        &self.fs
    }

    /// The tools this run resolves against: the wiring's when it resolved some, else the
    /// built-ins on this process — exactly what [`crate::executor::execute_target`] runs with.
    fn run_tools(&self) -> Result<BuildToolsOrRef<'_>, BuildError> {
        match &self.tools {
            Some(tools) => Ok(BuildToolsOrRef::Borrowed(tools)),
            None => Ok(BuildToolsOrRef::Owned(BuildTools {
                registry: ToolRegistry::builtin()
                    .map_err(|e| BuildError::Manifest(e.to_string()))?,
                host: Arc::clone(&self.host),
                sandbox: None,
            })),
        }
    }
}

/// The run's tools: the wiring's, borrowed, or the built-ins, built for this run.
enum BuildToolsOrRef<'a> {
    Borrowed(&'a BuildTools),
    Owned(BuildTools),
}

impl<'a> BuildToolsOrRef<'a> {
    fn as_ref(&self) -> &BuildTools {
        match self {
            BuildToolsOrRef::Borrowed(tools) => tools,
            BuildToolsOrRef::Owned(tools) => tools,
        }
    }
}

impl BuildTargetLister for TddyBuildEngine {
    fn list(&self, repo_root: &Path, query: &BuildListQuery) -> Result<Value, BuildError> {
        crate::service::build_list_json(self.fs.as_ref(), repo_root, query)
    }
}

#[async_trait]
impl BuildEngine for TddyBuildEngine {
    fn discover(&self, repo_root: &Path) -> Result<Vec<(PathBuf, BuildManifest)>, BuildError> {
        discover_build_manifests_on(self.fs.as_ref(), repo_root)
    }

    fn lower(
        &self,
        target: &BuildTarget,
        mode: BuildMode,
        registry: &PluginRegistry,
    ) -> Result<Vec<BuildAction>, BuildError> {
        lower_target(target, mode, registry)
    }

    async fn build(&self, request: BuildRequest) -> Result<Value, BuildError> {
        let manifests = discover_build_manifests_on(self.fs.as_ref(), &request.repo_root)?
            .into_iter()
            .map(|(_, manifest)| manifest)
            .collect();
        let graph = BuildGraph::from_manifests(manifests)?;
        let opts = ExecuteOptions {
            no_cache: request.no_cache,
            dry_run: request.dry_run,
            hermetic: request.hermetic,
            ..ExecuteOptions::on(
                Arc::clone(&self.fs),
                Arc::clone(&self.tasks),
                Arc::clone(&self.runtime),
                Arc::clone(&self.host),
            )
        };
        let tools = self.run_tools()?;
        let record = execute_target_with_tools(
            &request.repo_root,
            &graph,
            &request.target,
            &opts,
            request.mode,
            &request.registry,
            tools.as_ref(),
        )
        .await?;

        let mut value =
            serde_json::to_value(&record).map_err(|e| BuildError::Manifest(e.to_string()))?;
        if let Value::Object(map) = &mut value {
            map.insert("status".to_string(), Value::String("ok".to_string()));
        }
        Ok(value)
    }
}
