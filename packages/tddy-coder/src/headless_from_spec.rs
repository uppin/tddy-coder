//! The headless workflow backends from their tool definitions: an agent's `coding_agent.headless`
//! section renders each invocation, and the adapter it names reads the output
//! (`#agent-tools 6/12`, `9/12`; one backend for every agent since `15/19`).
//!
//! PRD: `docs/ft/coder/changelog/2026-11-03-headless-cursor-codex-oz-from-specs.md`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use tddy_git_exec_contract::GitProgram;

use tddy_actions_contract::ToolHost;
use tddy_coding_agent_specs_api::api::agent_files::{AgentFiles, HeadlessLaunch};
use tddy_core::SpecHeadlessBackend;

/// `cursor.yaml`'s `binary.env`: the variable that names the Cursor `agent` binary.
pub const CURSOR_BINARY_ENV: &str = "TDDY_CURSOR_AGENT";
/// `codex.yaml`'s `binary.env`: the variable that names the Codex CLI.
pub const CODEX_BINARY_ENV: &str = "TDDY_CODEX_CLI";

/// A [`ToolHost`] on which `binary_env` names `binary` (an explicit `--cursor-agent-path` /
/// `--codex-cli-path`), so the spec's own binary resolution honours the flag; everything else is
/// `inner`'s. With no `binary`, `inner` itself.
pub fn host_naming_binary(
    inner: Arc<dyn ToolHost>,
    binary_env: &'static str,
    binary: Option<&Path>,
) -> Arc<dyn ToolHost> {
    match binary {
        Some(binary) => Arc::new(HostNamingBinary {
            inner,
            binary_env,
            binary: binary.to_path_buf(),
        }),
        None => inner,
    }
}

struct HostNamingBinary {
    inner: Arc<dyn ToolHost>,
    binary_env: &'static str,
    binary: PathBuf,
}

impl ToolHost for HostNamingBinary {
    fn env_var(&self, name: &str) -> Option<String> {
        if name == self.binary_env {
            return Some(self.binary.to_string_lossy().into_owned());
        }
        self.inner.env_var(name)
    }

    fn path_dirs(&self) -> Vec<PathBuf> {
        self.inner.path_dirs()
    }

    fn is_executable_file(&self, path: &Path) -> bool {
        self.inner.is_executable_file(path)
    }

    fn canonicalize(&self, path: &Path) -> std::io::Result<PathBuf> {
        self.inner.canonicalize(path)
    }

    fn target_output(&self, binary: &tddy_actions_contract::TargetBinary) -> Option<PathBuf> {
        self.inner.target_output(binary)
    }
}

/// The workflow backend of the declared headless coding agent `agent` (`#agent-tools 15/19`) —
/// `claude`, `cursor`, `codex`, `oz`, or any agent a `<tddyhome>/tools` YAML declares with a
/// `coding_agent.headless` section naming a registered adapter: the registry loaded with
/// `tools_dir` applied, `agent` and its deps resolved against `host`, and a [`SpecHeadlessBackend`]
/// over the renderer `agents` builds, the section's protocol, its routed agent and its model
/// listing. Refused when the registry does not load, `agent` does not resolve, or its spec has no
/// usable headless section.
///
pub fn headless_backend_from_spec(
    agents: &dyn AgentFiles,
    git: GitProgram,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    agent: &str,
    tools_dir: &Path,
    host: Arc<dyn ToolHost>,
) -> anyhow::Result<SpecHeadlessBackend> {
    let HeadlessLaunch {
        spec,
        renderer,
        protocol,
        listing,
        routed,
    } = agents
        .headless(fs, tools_dir, agent, host.as_ref())
        .map_err(|error| anyhow::anyhow!(error))?;
    let curated = tddy_core::backend::BackendModels {
        models: spec
            .agent
            .models
            .curated
            .iter()
            .map(|model| tddy_core::backend::BackendModel::new(model.id(), model.label()))
            .collect(),
        default_model: spec.agent.models.default.clone(),
    };
    let backend = SpecHeadlessBackend::new(git, fs.clone(), renderer, protocol, routed)
        .with_curated_models(curated);
    Ok(match listing {
        Some(listing) => backend.with_model_listing(listing),
        None => backend,
    })
}
