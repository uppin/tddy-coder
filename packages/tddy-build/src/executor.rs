//! Execute a build target: lower → cache check → wave-based parallel run.

mod tool_run;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use tddy_actions_api::api::ActionRuntime;
use tddy_actions_contract::ToolHost;
use tddy_actions_tools::{ResolvedTool, ToolRegistry};
use tddy_task_api::api::{TaskHandle, TaskStatus, TasksFactory};

use crate::action_convert::build_action_to_spec;
use crate::cache::{compute_run_cache_key, lookup_cache_on, persist_cache_on, sanitize, CacheMode};
use crate::capabilities::BuildMode;
use crate::error::BuildError;
use crate::executor::tool_run::run_hermetic;
use crate::executor::tool_run::tool_error;
use crate::executor::tool_run::ToolRun;
use crate::graph::{action_waves, BuildGraph};
use crate::plugin::PluginRegistry;
use crate::proto::{ActionCacheEntry, BuildAction, FileFingerprint};

/// Where an action's tool links live: one directory per action, under the repository's build state.
const TOOL_LINK_ROOT: &str = ".tddy-build/tools";

/// Options controlling a build run.
pub struct ExecuteOptions {
    /// Bypass cache read and write.
    pub no_cache: bool,
    /// Emit the planned argv per action without executing anything.
    pub dry_run: bool,
    /// Cache read/write policy (ignored when `no_cache`).
    pub cache_mode: CacheMode,
    /// Run every action hermetically, as if each declared `sandbox: true` (`tddy build
    /// --hermetic`). Needs a [`BuildTools`] with an [`ActionSandbox`]; without one the run is
    /// refused, never silently unconfined.
    pub hermetic: bool,
    /// The filesystem port the run's cache, tool links and fingerprints go through.
    pub fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    /// The source of the task registry each action's run spawns on: a fresh one per action,
    /// as the caller hands the factory in.
    pub tasks: std::sync::Arc<dyn TasksFactory>,
    /// What runs an unconfined action as a task.
    pub runtime: std::sync::Arc<dyn ActionRuntime>,
    /// The host [`execute_target`] resolves the built-in tools against. A run with
    /// [`BuildTools`] resolves against theirs.
    pub host: std::sync::Arc<dyn ToolHost>,
}

impl ExecuteOptions {
    /// A cached, real (not dry), unconfined run through `fs`, each action spawned by `runtime`
    /// on a fresh registry from `tasks`; override the other fields with struct-update syntax.
    #[must_use]
    pub fn on(
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
        tasks: std::sync::Arc<dyn TasksFactory>,
        runtime: std::sync::Arc<dyn ActionRuntime>,
        host: std::sync::Arc<dyn ToolHost>,
    ) -> Self {
        Self {
            no_cache: false,
            dry_run: false,
            cache_mode: CacheMode::ReadWrite,
            hermetic: false,
            fs,
            tasks,
            runtime,
            host,
        }
    }
}

/// What a build resolves `tool_dep_ids` against, and how it runs hermetic actions
/// (`#agent-tools 4/12`).
pub struct BuildTools {
    /// The built-ins plus `<tddyhome>/tools` overrides; a run adds its inline tool targets.
    pub registry: ToolRegistry,
    /// The host tools resolve against. The executor wraps it so a [`TargetBinary`] answers with
    /// the producing target's output under the repository root.
    ///
    /// [`TargetBinary`]: tddy_actions_contract::TargetBinary
    pub host: Arc<dyn ToolHost>,
    /// Runs `sandbox: true` actions; `None` refuses them.
    pub sandbox: Option<Arc<dyn ActionSandbox>>,
}

impl BuildTools {
    /// The built-in tools with `tools_dir` (`<tddyhome>/tools`) applied as overrides, resolving
    /// against `host`, with no sandbox. The overrides are read through `fs`.
    pub fn load(
        fs: &dyn tddy_fs_contract::Fs,
        tools_dir: &Path,
        host: Arc<dyn ToolHost>,
    ) -> Result<Self, BuildError> {
        let builtin = ToolRegistry::builtin().map_err(tool_error)?;
        let registry = ToolRegistry::load_on(fs, builtin, tools_dir).map_err(tool_error)?;
        Ok(Self {
            registry,
            host,
            sandbox: None,
        })
    }

    /// The same tools, running hermetic actions through `sandbox`.
    pub fn with_sandbox(self, sandbox: Arc<dyn ActionSandbox>) -> Self {
        Self {
            sandbox: Some(sandbox),
            ..self
        }
    }
}

/// Result of running a single action: the port's [`ActionOutcome`]
/// ([`tddy_build_api::api::sandbox`]), re-exported at the old path.
pub use crate::api::sandbox::ActionOutcome;

/// The hermetic-action port, from the interface — the executor runs [`BuildTools`]' sandbox.
pub use crate::api::sandbox::ActionSandbox;

/// Result of building a target (its own actions, after deps are built).
#[derive(Debug, Clone, serde::Serialize)]
pub struct BuildRecord {
    pub target: String,
    pub actions: Vec<ActionOutcome>,
}

/// Build `target_id` (dependencies and group members first), running each
/// topological wave in parallel. Honors caching and `dry_run` per `opts`.
///
/// `mode` applies to `target_id` itself; its dependencies are always compiled.
///
/// Tool dependencies resolve against the built-in tools on `opts.host`, and no action runs in a
/// sandbox: [`execute_target_with_tools`] takes the `<tddyhome>/tools` overrides and a sandbox.
pub async fn execute_target(
    repo_root: &Path,
    graph: &BuildGraph,
    target_id: &str,
    opts: &ExecuteOptions,
    mode: BuildMode,
    registry: &PluginRegistry,
) -> Result<BuildRecord, BuildError> {
    let tools = BuildTools {
        registry: ToolRegistry::builtin().map_err(tool_error)?,
        host: Arc::clone(&opts.host),
        sandbox: None,
    };
    execute_target_with_tools(repo_root, graph, target_id, opts, mode, registry, &tools).await
}

/// [`execute_target`] with `tool_dep_ids` resolved through `tools` (`#agent-tools 4/12`).
///
/// - A tool target's binary that is another target's output makes that target build first
///   ([`BuildGraph::build_order`]).
/// - An action's `PATH` gets each resolved tool's link directory, ahead of the inherited `PATH`.
/// - An action with `sandbox: true`, or every action when `opts.hermetic`, runs through
///   `tools.sandbox`.
/// - The cache key covers the resolved tool binaries and whether the action runs hermetically
///   ([`crate::cache::compute_run_cache_key`]).
pub async fn execute_target_with_tools(
    repo_root: &Path,
    graph: &BuildGraph,
    target_id: &str,
    opts: &ExecuteOptions,
    mode: BuildMode,
    registry: &PluginRegistry,
    tools: &BuildTools,
) -> Result<BuildRecord, BuildError> {
    let order = graph.build_order(target_id)?;
    let mut plans: Vec<(String, Vec<BuildAction>)> = Vec::new();
    for current_target in order {
        let current_mode = if current_target == target_id {
            mode
        } else {
            BuildMode::Compile
        };
        let actions = graph.actions_for_mode(&current_target, current_mode, registry)?;
        if !actions.is_empty() {
            plans.push((current_target, actions));
        }
    }

    // Every tool the build names is read before the first action runs: a tool that does not parse
    // stops the build here, not partway through it.
    let run = ToolRun::new(
        repo_root,
        graph,
        tools,
        plans.iter().flat_map(|(_, actions)| actions),
    )?;
    let mut record = BuildRecord {
        target: target_id.to_string(),
        actions: Vec::new(),
    };
    for (current_target, actions) in &plans {
        log::info!("building target {}", current_target);
        let outcomes = run_target_actions(&run, current_target, actions, opts).await?;
        if current_target == target_id {
            record.actions = outcomes;
        }
    }

    Ok(record)
}

/// Expose each tool of `closure` by its command in `links`: one symlink per command, to its binary.
/// A link an earlier run left is replaced, so a re-resolved binary is never reached by a stale name.
fn link_tools(
    fs: &dyn tddy_fs_contract::Fs,
    links: &Path,
    closure: &[ResolvedTool],
) -> Result<(), BuildError> {
    fs.create_dir_all(links).map_err(|e| io_error(links, e))?;
    for tool in closure {
        let link = links.join(&tool.command);
        // A link that is absent is the normal case; anything else is reported by `symlink_file`.
        let _ = fs.remove_file(&link);
        symlink_file(&tool.binary, &link).map_err(|e| io_error(&link, e))?;
    }
    Ok(())
}

#[cfg(unix)]
fn symlink_file(target: &Path, link: &Path) -> std::io::Result<()> {
    // A link creation is a link act, on `libc` like the port's other descriptor acts:
    // the port has no link operation.
    use std::os::unix::ffi::OsStrExt;
    let c_target = std::ffi::CString::new(target.as_os_str().as_bytes())?;
    let c_link = std::ffi::CString::new(link.as_os_str().as_bytes())?;
    if unsafe { libc::symlink(c_target.as_ptr(), c_link.as_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(unix))]
fn symlink_file(_target: &Path, _link: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "tool links need a unix host",
    ))
}

/// Where `action`'s tool links live: one directory per action, under the repository's build state.
fn tool_link_dir(repo_root: &Path, target_id: &str, action_id: &str) -> PathBuf {
    repo_root
        .join(TOOL_LINK_ROOT)
        .join(sanitize(target_id))
        .join(sanitize(action_id))
        .join("bin")
}

/// `PATH` with `links` first, ahead of the inherited `PATH`.
fn path_with(links: &Path) -> String {
    match std::env::var("PATH") {
        Ok(existing) => format!("{}:{existing}", links.display()),
        Err(_) => links.display().to_string(),
    }
}

/// The fingerprint of one tool binary, as an input's is: its path, size and mtime.
fn file_fingerprint(
    fs: &dyn tddy_fs_contract::Fs,
    path: &Path,
) -> Result<FileFingerprint, BuildError> {
    let metadata = fs.metadata_follow(path).map_err(|e| io_error(path, e))?;
    let mtime_ms = metadata
        .modified
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    Ok(FileFingerprint {
        path: path.to_string_lossy().into_owned(),
        size: metadata.len,
        mtime_ms,
    })
}

fn io_error(path: &Path, error: std::io::Error) -> BuildError {
    BuildError::Io(format!("{}: {error}", path.display()))
}

/// Create the parent directory of each declared output. Many tools (e.g. compilers, `docker build
/// --iidfile`) do not create the directory for a declared output.
fn prepare_outputs(fs: &dyn tddy_fs_contract::Fs, repo_root: &Path, action: &BuildAction) {
    for output in &action.outputs {
        if let Some(parent) = repo_root.join(&output.path).parent() {
            let _ = fs.create_dir_all(parent);
        }
    }
}

async fn run_target_actions(
    run: &ToolRun<'_>,
    target_id: &str,
    actions: &[BuildAction],
    opts: &ExecuteOptions,
) -> Result<Vec<ActionOutcome>, BuildError> {
    let waves = action_waves(actions)?;
    let mut outcomes: Vec<Option<ActionOutcome>> = vec![None; actions.len()];

    for wave in waves {
        let futures = wave.iter().map(|&idx| {
            let action = &actions[idx];
            run_one(run, target_id, action, opts)
        });
        let results = futures::future::join_all(futures).await;
        for (&idx, result) in wave.iter().zip(results.into_iter()) {
            outcomes[idx] = Some(result?);
        }
    }

    Ok(outcomes
        .into_iter()
        .map(|o| o.expect("every action ran"))
        .collect())
}

async fn run_one(
    run: &ToolRun<'_>,
    target_id: &str,
    action: &BuildAction,
    opts: &ExecuteOptions,
) -> Result<ActionOutcome, BuildError> {
    if opts.dry_run {
        return Ok(ActionOutcome {
            action_id: action.id.clone(),
            cached: false,
            exit_code: 0,
            argv: action.command.clone(),
            stdout: String::new(),
            stderr: String::new(),
        });
    }

    let use_cache = !opts.no_cache;
    let fingerprints = fingerprint_inputs(&*opts.fs, run.repo_root, action);
    let closure = run.closure(action)?;
    let tool_fingerprints = closure
        .iter()
        .map(|tool| file_fingerprint(&*opts.fs, &tool.binary))
        .collect::<Result<Vec<_>, _>>()?;
    let hermetic = opts.hermetic || action.sandbox;
    let cache_key = compute_run_cache_key(action, &fingerprints, &tool_fingerprints, hermetic);

    if use_cache
        && lookup_cache_on(&*opts.fs, run.repo_root, target_id, &action.id, &cache_key).is_some()
    {
        log::debug!("cache hit for action {} (target {})", action.id, target_id);
        return Ok(ActionOutcome {
            action_id: action.id.clone(),
            cached: true,
            exit_code: 0,
            argv: action.command.clone(),
            stdout: String::new(),
            stderr: String::new(),
        });
    }
    log::debug!("cache miss for action {} (target {})", action.id, target_id);
    log::debug!("running action {}: {:?}", action.id, action.command);

    prepare_outputs(&*opts.fs, run.repo_root, action);
    let outcome = if hermetic {
        run_hermetic(run, action, &closure).await?
    } else {
        run_action(opts, run.repo_root, target_id, action, &closure).await?
    };

    if outcome.exit_code == 0 && use_cache && opts.cache_mode.writes() {
        let entry = ActionCacheEntry {
            schema_version: 1,
            cache_key,
            created_at_ms: now_ms(),
            input_fingerprints: fingerprints,
            output_paths: action.outputs.iter().map(|o| o.path.clone()).collect(),
            action_id: action.id.clone(),
            target_id: target_id.to_string(),
        };
        persist_cache_on(&*opts.fs, run.repo_root, target_id, &entry)?;
        log::debug!(
            "persisted cache entry for action {} (target {})",
            action.id,
            target_id
        );
    }

    Ok(outcome)
}

async fn run_action(
    opts: &ExecuteOptions,
    repo_root: &Path,
    target_id: &str,
    action: &BuildAction,
    closure: &[ResolvedTool],
) -> Result<ActionOutcome, BuildError> {
    let fs = &*opts.fs;
    let argv = action.command.clone();
    if argv.is_empty() {
        return Err(BuildError::Exec(format!(
            "action {} has an empty command",
            action.id
        )));
    }

    let mut spec = build_action_to_spec(repo_root, action);
    if spec.working_dir.is_none() {
        spec.working_dir = Some(repo_root.to_path_buf());
    }
    if !closure.is_empty() {
        let links = tool_link_dir(repo_root, target_id, &action.id);
        link_tools(fs, &links, closure)?;
        spec.env.insert("PATH".to_string(), path_with(&links));
    }

    let tasks = opts.tasks.new_tasks();
    let handle = opts
        .runtime
        .spawn(tasks.as_ref(), spec, "tddy-build".to_string())
        .await
        .map_err(|e| BuildError::Exec(e.to_string()))?;
    wait_task_terminal(&handle).await;

    let exit_code = match handle.status() {
        TaskStatus::Completed { exit_code } => exit_code.unwrap_or(-1),
        TaskStatus::Cancelled => -1,
        TaskStatus::Failed { .. } => -1,
        _ => -1,
    };
    let stdout = handle
        .channel("stdout")
        .map(|ch| String::from_utf8_lossy(&ch.replay_capture()).into_owned())
        .unwrap_or_default();
    let stderr = handle
        .channel("stderr")
        .map(|ch| String::from_utf8_lossy(&ch.replay_capture()).into_owned())
        .unwrap_or_default();

    Ok(ActionOutcome {
        action_id: action.id.clone(),
        cached: false,
        exit_code,
        argv,
        stdout,
        stderr,
    })
}

async fn wait_task_terminal(handle: &TaskHandle) {
    let mut rx = handle.status_watch();
    loop {
        if rx.borrow().is_terminal() {
            return;
        }
        if rx.changed().await.is_err() {
            return;
        }
    }
}

fn fingerprint_inputs(
    fs: &dyn tddy_fs_contract::Fs,
    repo_root: &Path,
    action: &BuildAction,
) -> Vec<FileFingerprint> {
    let mut fingerprints: Vec<FileFingerprint> = Vec::new();
    for file_set in &action.inputs {
        let base = if file_set.root.is_empty() {
            repo_root.to_path_buf()
        } else {
            repo_root.join(&file_set.root)
        };
        for include in &file_set.include {
            let pattern = base.join(include);
            let Ok(matcher) = glob::Pattern::new(&pattern.to_string_lossy()) else {
                continue;
            };
            // The include pattern is matched against the port's walk of `base`
            // rather than `glob`'s own disk walk.
            let mut pending = vec![base.clone()];
            let mut paths: Vec<std::path::PathBuf> = Vec::new();
            while let Some(dir) = pending.pop() {
                for entry in fs.read_dir(&dir).unwrap_or_default() {
                    match fs.metadata(&entry).map(|m| m.kind) {
                        Ok(tddy_fs_contract::FsKind::Dir) => pending.push(entry),
                        Ok(tddy_fs_contract::FsKind::File) => {
                            if matcher.matches_path(&entry) {
                                paths.push(entry);
                            }
                        }
                        _ => continue,
                    }
                }
            }
            paths.sort();
            for path in paths {
                let Ok(metadata) = fs.metadata_follow(&path) else {
                    continue;
                };
                let relative = path
                    .strip_prefix(repo_root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .into_owned();
                let mtime_ms = metadata
                    .modified
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                fingerprints.push(FileFingerprint {
                    path: relative,
                    size: metadata.len,
                    mtime_ms,
                });
            }
        }
    }
    fingerprints.sort_by(|a, b| a.path.cmp(&b.path));
    fingerprints.dedup_by(|a, b| a.path == b.path);
    fingerprints
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
