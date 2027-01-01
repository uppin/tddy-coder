//! The one-call target start (#host-launch 3/5): everything a start or resume places
//! on a Coder or SSH target today, carried by one JSON manifest to the host's
//! installed `tddy-start-session` script.
//!
//! The manifest crosses the call's stdin base64-encoded with an explicit length and
//! an end marker: `coder ssh` always allocates a pty, stdin there never sees EOF and
//! `onlcr` rewrites newlines, so a raw JSON stdin would arrive mangled or never end.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tddy_host_roster_api::api::launch_scripts::{
    CachedLaunchScripts, HostLaunchScript, HostLaunchScriptSet,
};
use tddy_host_roster_scripts::{repo_key_for, LAUNCH_BIN_DIR, START_SCRIPT_NAME};
use tddy_remote_shell::RemoteShell;

/// The start script's command on a target, from node 2's install surface: the name
/// node 1's store caches, in node 2's bin dir. One spelling, shared with the install.
pub fn start_script_command() -> String {
    format!("{LAUNCH_BIN_DIR}/{START_SCRIPT_NAME}")
}

/// [`start_script_command`] in resume mode: the same gate and one call as a start.
pub fn resume_script_command() -> String {
    format!("{} --resume", start_script_command())
}

/// One file the start script places on the target: where it lands and what it holds. Most paths
/// are worktree-relative (an absolute path lands verbatim); the session pointer and its wrapper
/// arrive as target-absolute session-home paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestFile {
    pub path: String,
    pub contents: String,
    /// The script installs this file executable (`0755`): the per-session `tddy-tools` wrapper.
    /// Absent (scripts that predate the wrapper read the file `0644`) when false.
    #[serde(default, skip_serializing_if = "is_not_executable")]
    pub executable: bool,
}

fn is_not_executable(executable: &bool) -> bool {
    !executable
}

/// Everything one target start needs, as the start script reads it.
///
/// `files` holds every file the legacy many-call path would place on the target before the
/// agent starts, at the paths it would place them: the rendered slot files (the prompt, the
/// hooks settings, the system prompt the argv names), the session files the argv names out of
/// the session directory (rewritten to the worktree's `.tddy/`), and the session pointer. The
/// script writes them all, in order, before it starts the agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchManifest {
    pub session_id: String,
    pub worktree_path: String,
    pub files: Vec<ManifestFile>,
    pub agent_argv: Vec<String>,
    #[serde(default)]
    pub environment: BTreeMap<String, String>,
    /// The SHA-256 cached for the host's start script; the gate compares it with
    /// the installed hash before any call is made.
    pub expected_script_sha256: String,
    /// The worktree's own script set (#host-launch 5/5): the start script installs
    /// these into `<worktree>/.tddy/bin` before the agent launches. Empty when the
    /// repository has none cached — and then the framed manifest is byte-identical
    /// to node 3's, which never named the field.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub worktree_scripts: Vec<ManifestFile>,
}

/// The order of a target agent's `PATH`: its worktree's bin first, then the host's `~/.tddy/bin`,
/// then what the target login already had — as the start script builds it on the target, where
/// `~` and `$PATH` expand. Never sent in a manifest ([`place_agent_path`]).
pub fn target_agent_path(worktree_path: &str) -> String {
    format!("{worktree_path}/.tddy/bin:~/.tddy/bin:$PATH")
}

/// Set the agent's `PATH` in a one-call manifest's `environment`: a hooked launch's `shim` directory
/// before the `PATH` the launch carries (or the target login's own, as the shim install reported
/// it). A launch with no shim carries no `PATH` of its own making: the start script exports every
/// manifest value verbatim, so a `PATH` naming `~` or `$PATH` would replace the login's with words
/// nothing expands, and the script already builds [`target_agent_path`]'s order on the target from
/// the login's own `PATH`.
pub fn place_agent_path(
    environment: &mut BTreeMap<String, String>,
    shim: Option<&crate::shim_install::ShimInstall>,
) {
    if let Some(install) = shim {
        let base = environment
            .remove("PATH")
            .unwrap_or_else(|| install.target_path.clone());
        environment.insert(
            "PATH".to_string(),
            crate::shim_install::shim_path_value(&install.shim_dir, &base),
        );
    }
}

/// What the start script reports on its last stdout line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchScriptResult {
    pub tmux_session: String,
    pub agent_pid: Option<u32>,
}

/// Why a one-call start did not happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchStartError {
    /// No script is cached for the host, none is recorded installed, or the two
    /// hashes differ. The message names the explicit `legacy_connect` retry; nothing
    /// fell back on its own.
    ScriptNotReady(String),
    /// The one call ran and failed, in its own words.
    ScriptFailed(String),
    /// The call's answer could not be read as a launch result.
    BadResult(String),
}

impl std::fmt::Display for LaunchStartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ScriptNotReady(why) => write!(f, "{why}"),
            Self::ScriptFailed(why) => write!(f, "the host launch script failed: {why}"),
            Self::BadResult(why) => {
                write!(f, "the host launch script's answer was unreadable: {why}")
            }
        }
    }
}

impl std::error::Error for LaunchStartError {}

/// `manifest` as it crosses stdin: a `TDDY-MANIFEST <json-bytes> <base64-bytes>` line,
/// the base64 body, and a `TDDY-MANIFEST-END` line.
pub fn frame_manifest(manifest: &LaunchManifest) -> Vec<u8> {
    use base64::Engine as _;

    let json = serde_json::to_vec(manifest).expect("a launch manifest serializes");
    let body = base64::engine::general_purpose::STANDARD.encode(&json);
    format!(
        "TDDY-MANIFEST {} {}\n{body}\nTDDY-MANIFEST-END\n",
        json.len(),
        body.len()
    )
    .into_bytes()
}

/// Read a framed manifest back, tolerating the `\r\n` a pty's `onlcr` makes of `\n`.
pub fn unframe_manifest(bytes: &[u8]) -> Result<LaunchManifest, LaunchStartError> {
    use base64::Engine as _;

    // A pty's `onlcr` rewrites every `\n` as `\r\n`; base64 holds no carriage return
    // and `serde_json` never emits a raw one, so every `\r` here is the pty's.
    let text: Vec<u8> = bytes
        .iter()
        .copied()
        .filter(|byte| *byte != b'\r')
        .collect();
    let text = String::from_utf8(text).map_err(|error| {
        LaunchStartError::BadResult(format!("the framed manifest is not text: {error}"))
    })?;
    let mut lines = text.split('\n');
    let header = lines.next().unwrap_or_default();
    let (json_len, body_len) = parse_header(header)?;
    let mut body = String::new();
    let mut ended = false;
    for line in lines {
        if line == "TDDY-MANIFEST-END" {
            ended = true;
            break;
        }
        body.push_str(line);
    }
    if !ended {
        return Err(LaunchStartError::BadResult(
            "the framed manifest never ended: no TDDY-MANIFEST-END line".to_string(),
        ));
    }
    if body.len() != body_len {
        return Err(LaunchStartError::BadResult(format!(
            "the framed manifest's body holds {} base64 bytes, not the {} its header names",
            body.len(),
            body_len
        )));
    }
    let json = base64::engine::general_purpose::STANDARD
        .decode(&body)
        .map_err(|error| {
            LaunchStartError::BadResult(format!("the framed manifest is not base64: {error}"))
        })?;
    if json.len() != json_len {
        return Err(LaunchStartError::BadResult(format!(
            "the framed manifest holds {} JSON bytes, not the {} its header names",
            json.len(),
            json_len
        )));
    }
    serde_json::from_slice(&json).map_err(|error| {
        LaunchStartError::BadResult(format!("the framed manifest is not a manifest: {error}"))
    })
}

/// The `TDDY-MANIFEST <json-bytes> <base64-bytes>` header's two lengths.
fn parse_header(header: &str) -> Result<(usize, usize), LaunchStartError> {
    let rest = header.strip_prefix("TDDY-MANIFEST ").ok_or_else(|| {
        LaunchStartError::BadResult(format!(
            "the framed manifest opens {header:?}, not with TDDY-MANIFEST"
        ))
    })?;
    let mut lengths = rest.split_whitespace();
    let json_len = lengths
        .next()
        .unwrap_or_default()
        .parse::<usize>()
        .map_err(|_| {
            LaunchStartError::BadResult(format!(
                "the framed manifest's header names no JSON length: {header:?}"
            ))
        })?;
    let body_len = lengths
        .next()
        .unwrap_or_default()
        .parse::<usize>()
        .map_err(|_| {
            LaunchStartError::BadResult(format!(
                "the framed manifest's header names no body length: {header:?}"
            ))
        })?;
    Ok((json_len, body_len))
}

/// The gate's refusal, naming the explicit retry: set `legacy_connect` for the
/// previous many-call path. Nothing falls back on its own.
fn not_ready(why: &str) -> LaunchStartError {
    LaunchStartError::ScriptNotReady(format!(
        "{why}; set legacy_connect to start through the previous many-call path instead"
    ))
}

/// The cached hash `manifest` names, once the gate below has passed it.
fn check_gate(
    manifest: &LaunchManifest,
    installed_script_sha256: Option<&str>,
) -> Result<(), LaunchStartError> {
    if manifest.expected_script_sha256.trim().is_empty() {
        return Err(not_ready("no launch script is cached for this host"));
    }
    match installed_script_sha256 {
        Some(installed) if installed == manifest.expected_script_sha256 => Ok(()),
        Some(installed) => Err(not_ready(&format!(
            "the host's installed launch script ({installed}) is not the cached one ({})",
            manifest.expected_script_sha256
        ))),
        None => Err(not_ready(
            "no launch script is recorded installed on this host",
        )),
    }
}

/// Start through the host's installed script: fail before any call when the cached
/// and installed hashes do not both exist and agree, naming `legacy_connect`;
/// otherwise make exactly one remote call and read its result line.
pub async fn start_via_launch_script(
    shell: &dyn RemoteShell,
    manifest: &LaunchManifest,
    installed_script_sha256: Option<&str>,
) -> Result<LaunchScriptResult, LaunchStartError> {
    run_launch_script(
        shell,
        manifest,
        installed_script_sha256,
        &start_script_command(),
    )
    .await
}

/// Resume through the host's installed script: the same gate and one call as
/// [`start_via_launch_script`], with the script's `--resume` mode.
pub async fn resume_via_launch_script(
    shell: &dyn RemoteShell,
    manifest: &LaunchManifest,
    installed_script_sha256: Option<&str>,
) -> Result<LaunchScriptResult, LaunchStartError> {
    run_launch_script(
        shell,
        manifest,
        installed_script_sha256,
        &resume_script_command(),
    )
    .await
}

/// [`start_via_launch_script`] and [`resume_via_launch_script`], through `command`.
async fn run_launch_script(
    shell: &dyn RemoteShell,
    manifest: &LaunchManifest,
    installed_script_sha256: Option<&str>,
    command: &str,
) -> Result<LaunchScriptResult, LaunchStartError> {
    check_gate(manifest, installed_script_sha256)?;
    let output = shell
        .exec(tddy_remote_shell::ExecRequest::new(command).with_stdin(frame_manifest(manifest)))
        .await
        .map_err(|error| LaunchStartError::ScriptFailed(error.to_string()))?;
    if output.status != 0 {
        return Err(LaunchStartError::ScriptFailed(script_failure_words(
            &output,
        )));
    }
    read_script_result(&output.stdout)
}

/// A failed script run in its own words: its stderr, or its stdout when stderr is
/// silent, or its bare status when both are.
fn script_failure_words(output: &tddy_remote_shell::ExecOutput) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !stderr.is_empty() {
        return stderr;
    }
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if !stdout.is_empty() {
        return stdout;
    }
    format!("the script exited with status {}", output.status)
}

/// The script's answer: its last non-empty stdout line as [`LaunchScriptResult`].
fn read_script_result(stdout: &[u8]) -> Result<LaunchScriptResult, LaunchStartError> {
    let text = String::from_utf8_lossy(stdout);
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    // The whole answer usually is the result line; a chatty script may print before it.
    if let Ok(result) = serde_json::from_str::<LaunchScriptResult>(text.trim()) {
        return Ok(result);
    }
    let Some(last) = lines.next_back() else {
        return Err(LaunchStartError::BadResult(
            "the host launch script printed no result line".to_string(),
        ));
    };
    serde_json::from_str(last).map_err(|error| {
        LaunchStartError::BadResult(format!(
            "the host launch script's result line is not a launch result: {error}"
        ))
    })
}

/// The previous many-call target launch, as the start flow still runs it. The
/// one-call path adapts nothing of it; `legacy_connect` selects it whole.
#[async_trait::async_trait]
pub trait LegacyTargetLaunch: Send + Sync {
    async fn launch_legacy(
        &self,
        manifest: &LaunchManifest,
    ) -> Result<LaunchScriptResult, LaunchStartError>;
}

/// [`LegacyTargetLaunch`] as a closure, for the wiring: the existing many-call path
/// needs no new type, only this adapter around the function that still runs it.
pub struct FnLegacy<F>(pub F);

#[async_trait::async_trait]
impl<F, Fut> LegacyTargetLaunch for FnLegacy<F>
where
    F: Fn(&LaunchManifest) -> Fut + Send + Sync,
    Fut: std::future::Future<Output = Result<LaunchScriptResult, LaunchStartError>> + Send,
{
    async fn launch_legacy(
        &self,
        manifest: &LaunchManifest,
    ) -> Result<LaunchScriptResult, LaunchStartError> {
        (self.0)(manifest).await
    }
}

/// Launch a target session: through the host's script in one call, or — only when
/// `legacy_connect` was set explicitly by the caller — through the legacy many-call
/// path, which never touches the script. `resume` runs the script's `--resume` mode,
/// as a resume relaunches the agent where a start launches it.
pub async fn launch_target_session(
    shell: &dyn RemoteShell,
    manifest: &LaunchManifest,
    installed_script_sha256: Option<&str>,
    legacy_connect: bool,
    legacy: &dyn LegacyTargetLaunch,
    resume: bool,
) -> Result<LaunchScriptResult, LaunchStartError> {
    if legacy_connect {
        return legacy.launch_legacy(manifest).await;
    }
    if resume {
        return resume_via_launch_script(shell, manifest, installed_script_sha256).await;
    }
    start_via_launch_script(shell, manifest, installed_script_sha256).await
}

/// A launch's slot files as manifest files: the paths the agent is told, verbatim, with
/// their contents. A file whose bytes are not UTF-8 cannot travel in the JSON manifest;
/// naming it is the error, not guessing at its bytes.
pub fn manifest_files_of_slot_files(
    slot_files: &[(std::path::PathBuf, Vec<u8>)],
) -> Result<Vec<ManifestFile>, String> {
    slot_files
        .iter()
        .map(|(path, bytes)| {
            let contents = std::str::from_utf8(bytes).map_err(|_| {
                format!(
                    "the slot file {} is not UTF-8: the one-call manifest carries text only",
                    path.display()
                )
            })?;
            Ok(ManifestFile {
                path: path.to_string_lossy().into_owned(),
                contents: contents.to_string(),
                executable: false,
            })
        })
        .collect()
}

/// A launch's session pointer as a manifest file: the target-absolute
/// `$HOME/.tddy/sessions/<session_id>/session.json`, so the script's file placement leaves the
/// same file the legacy many-call path places — never inside a repository.
pub fn manifest_file_of_session_pointer(
    session_id: &str,
    home: &str,
    pointer: &tddy_core::session_pointer::SessionPointer,
) -> Result<ManifestFile, String> {
    let contents = serde_json::to_vec_pretty(pointer)
        .map_err(|error| format!("the session pointer cannot be encoded: {error}"))?;
    let contents = String::from_utf8(contents)
        .map_err(|error| format!("the session pointer cannot be encoded: {error}"))?;
    Ok(ManifestFile {
        path: format!("{home}/.tddy/sessions/{session_id}/session.json"),
        contents,
        executable: false,
    })
}

/// A launch's per-session `tddy-tools` wrapper as a manifest file: the target-absolute
/// `$HOME/.tddy/sessions/<session_id>/bin/tddy-tools`, installed executable, exec'ing the
/// target's own `tddy-tools` with the placed pointer file.
pub fn manifest_file_of_session_tools_wrapper(
    session_id: &str,
    home: &str,
    real_tddy_tools: &str,
) -> ManifestFile {
    ManifestFile {
        path: format!("{home}/.tddy/sessions/{session_id}/bin/tddy-tools"),
        contents: tddy_core::session_pointer::render_session_tools_wrapper(
            real_tddy_tools,
            &format!("{home}/.tddy/sessions/{session_id}/session.json"),
        ),
        executable: true,
    }
}

/// How a target start reaches its launch, decided before any call is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetLaunchGate {
    /// `legacy_connect` was set: the previous many-call path, which never touches
    /// the script.
    LegacyExplicit,
    /// No launch script is cached for the host yet: the previous many-call path, as
    /// today. The gate engages once an operator tailors and caches a script.
    LegacyUntailored,
    /// A script is cached: the gate's two hashes, as [`launch_target_session`] reads
    /// them — `expected` from the host's cached script, `installed` from what the install
    /// recorded. A missing or stale install fails hard there, naming `legacy_connect`.
    OneCall {
        expected_script_sha256: String,
        installed_script_sha256: Option<String>,
    },
}

/// [`TargetLaunchGate`] for a target whose host has `cached`, if any, cached as its start
/// script — `None` when nothing was ever put for this host.
pub fn decide_target_launch(
    legacy_connect: bool,
    cached: Option<&HostLaunchScript>,
) -> TargetLaunchGate {
    if legacy_connect {
        return TargetLaunchGate::LegacyExplicit;
    }
    match cached {
        None => TargetLaunchGate::LegacyUntailored,
        Some(script) => TargetLaunchGate::OneCall {
            expected_script_sha256: script.sha256.clone(),
            installed_script_sha256: script.installed_sha256.clone(),
        },
    }
}

/// The start script's entry in `set`, by node 2's file name — `None` when this host
/// has nothing cached under it.
pub fn cached_start_script(set: &HostLaunchScriptSet) -> Option<&HostLaunchScript> {
    set.scripts
        .iter()
        .find(|script| script.name == START_SCRIPT_NAME)
}

/// The worktree scripts a one-call start or resume on `target` carries for the
/// repository at `repo_clone_url` (#host-launch 5/5): the set cached in the tddy home
/// `tddy_home` for the session's host and that repository, as manifest files. Empty when
/// the target is local, the repository URL is empty, or nothing was cached for the pair —
/// and then the start is exactly node 3's, with no extra remote call. A launch scripts
/// file that cannot be read or parsed is an error naming it, never an empty set, and so is a
/// launch that has to read the file on a host given no launch scripts.
pub fn worktree_scripts_for_launch(
    scripts: Option<&dyn CachedLaunchScripts>,
    tddy_home: &std::path::Path,
    target: Option<&tddy_core::SessionTarget>,
    repo_clone_url: &str,
) -> Result<Vec<ManifestFile>, String> {
    let suffix = match target.and_then(roster_host_id_suffix) {
        Some(suffix) => suffix,
        None => return Ok(Vec::new()),
    };
    if repo_clone_url.trim().is_empty() {
        return Ok(Vec::new());
    }
    let repo_key = repo_key_for(repo_clone_url);
    let sets = given(scripts)?
        .worktree_scripts(tddy_home)
        .map_err(|err| err.to_string())?;
    Ok(sets
        .iter()
        .find(|set| set.host_id.ends_with(suffix.as_str()) && set.repo_key == repo_key)
        .map(|set| {
            set.scripts
                .iter()
                .map(|script| ManifestFile {
                    path: script.name.clone(),
                    contents: script.body.clone(),
                    executable: false,
                })
                .collect()
        })
        .unwrap_or_default())
}

/// The launch scripts this session host was given, for a launch that has to read them.
fn given(scripts: Option<&dyn CachedLaunchScripts>) -> Result<&dyn CachedLaunchScripts, String> {
    scripts.ok_or_else(|| "this session host was given no launch scripts".to_string())
}

/// The roster id suffix of `target`'s host: the part after the daemon instance id in
/// node 1's scheme (`{local}/ssh/<alias>`, `{local}/coder/<account>/<owner>/<ws>`).
/// The daemon instance id is left out because a start or resume does not know the id its
/// daemon routes under; the host-level store holds what this daemon's rosters put.
pub fn roster_host_id_suffix(target: &tddy_core::SessionTarget) -> Option<String> {
    match target {
        tddy_core::SessionTarget::Ssh { config_host, .. } => {
            let host = config_host.trim();
            if host.is_empty() {
                return None;
            }
            Some(format!("/ssh/{host}"))
        }
        tddy_core::SessionTarget::Coder {
            account_id,
            owner,
            workspace,
            ..
        } => {
            let (account, owner, workspace) = (account_id.trim(), owner.trim(), workspace.trim());
            if account.is_empty() || owner.is_empty() || workspace.is_empty() {
                return None;
            }
            Some(format!("/coder/{account}/{owner}/{workspace}"))
        }
    }
}

/// The start script cached for `target`'s host in the tddy home `tddy_home` — `None`
/// when nothing was ever put for this host. Entries carry no operator, but every put for
/// one host lands under one id, so a suffix match inside one tddy home's file is exact.
/// A launch scripts file that cannot be read or parsed is an error naming it, never
/// `None`: a host whose script is cached must not silently fall back to the many-call
/// path.
pub fn cached_script_for_launch(
    scripts: Option<&dyn CachedLaunchScripts>,
    tddy_home: &std::path::Path,
    target: &tddy_core::SessionTarget,
) -> Result<Option<HostLaunchScript>, String> {
    let Some(suffix) = roster_host_id_suffix(target) else {
        return Ok(None);
    };
    let sets = given(scripts)?
        .host_scripts(tddy_home)
        .map_err(|err| err.to_string())?;
    Ok(sets
        .iter()
        .find(|set| set.host_id.ends_with(suffix.as_str()))
        .and_then(cached_start_script)
        .cloned())
}

/// What session `session_id`'s launch on `target` does: [`decide_target_launch`] over the
/// start script cached for the host in the tddy home `tddy_home`, if any. The decision is
/// logged with the host; a local launch (no target) decides nothing worth a line. A store
/// that cannot be read fails the launch, and so does having none to read on a target.
pub fn gate_for_launch(
    scripts: Option<&dyn CachedLaunchScripts>,
    tddy_home: &std::path::Path,
    session_id: &str,
    target: Option<&tddy_core::SessionTarget>,
    legacy_connect: bool,
) -> Result<TargetLaunchGate, String> {
    let Some(target) = target else {
        return Ok(decide_target_launch(legacy_connect, None));
    };
    let cached = if legacy_connect {
        None
    } else {
        cached_script_for_launch(scripts, tddy_home, target)?
    };
    let gate = decide_target_launch(legacy_connect, cached.as_ref());
    let host = roster_host_id_suffix(target).unwrap_or_else(|| "<unnamed>".to_string());
    let path = match &gate {
        TargetLaunchGate::OneCall { .. } => "one call through its installed launch script",
        TargetLaunchGate::LegacyUntailored => {
            "many-call path, no launch script is cached for this host"
        }
        TargetLaunchGate::LegacyExplicit => "many-call path, legacy_connect was set",
    };
    log::info!("session {session_id}: target launch on host {host}: {path}");
    Ok(gate)
}

/// The tddy home of a session dir: `<tddy home>/sessions/<id>` names it two levels up. A
/// path of any other shape is refused, never guessed.
pub fn tddy_home_of_session_dir(
    session_dir: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    session_dir
        .parent()
        .filter(|sessions| {
            sessions.file_name() == Some(std::ffi::OsStr::new(tddy_core::output::SESSIONS_SUBDIR))
        })
        .and_then(std::path::Path::parent)
        .filter(|home| !home.as_os_str().is_empty())
        .map(std::path::Path::to_path_buf)
        .ok_or_else(|| {
            format!(
                "session dir {} is not <tddy home>/sessions/<id>",
                session_dir.display()
            )
        })
}

/// The roster id of `target`'s host, as node 1's session source derives it: the same
/// string a put for this target's host is cached under, so the start reads back what
/// the install recorded.
pub fn host_id_of_session_target(
    local_daemon_id: &str,
    target: &tddy_core::SessionTarget,
) -> Option<String> {
    match target {
        tddy_core::SessionTarget::Ssh { config_host, .. } => {
            let host = config_host.trim();
            if host.is_empty() {
                return None;
            }
            Some(format!("{local_daemon_id}/ssh/{host}"))
        }
        tddy_core::SessionTarget::Coder {
            account_id,
            owner,
            workspace,
            ..
        } => {
            let (account, owner, workspace) = (account_id.trim(), owner.trim(), workspace.trim());
            if account.is_empty() || owner.is_empty() || workspace.is_empty() {
                return None;
            }
            Some(format!(
                "{local_daemon_id}/coder/{account}/{owner}/{workspace}"
            ))
        }
    }
}

#[cfg(test)]
mod gate_tests {
    use super::*;
    use tddy_host_roster_api::api::launch_scripts::WorktreeLaunchScriptSet;
    use tddy_host_roster_api::api::roster_values::RosterError;

    fn a_cached_script() -> HostLaunchScript {
        HostLaunchScript {
            name: START_SCRIPT_NAME.to_string(),
            body: "body".to_string(),
            sha256: "abc123".to_string(),
            updated_unix_ms: 0,
            installed_sha256: Some("abc123".to_string()),
        }
    }

    #[test]
    fn legacy_connect_selects_the_many_call_path_whatever_is_cached() {
        assert_eq!(
            decide_target_launch(true, Some(&a_cached_script())),
            TargetLaunchGate::LegacyExplicit
        );
        assert_eq!(
            decide_target_launch(true, None),
            TargetLaunchGate::LegacyExplicit
        );
    }

    #[test]
    fn nothing_cached_stays_on_the_many_call_path() {
        assert_eq!(
            decide_target_launch(false, None),
            TargetLaunchGate::LegacyUntailored
        );
    }

    #[test]
    fn a_cached_script_carries_both_hashes_to_the_gate() {
        assert_eq!(
            decide_target_launch(false, Some(&a_cached_script())),
            TargetLaunchGate::OneCall {
                expected_script_sha256: "abc123".to_string(),
                installed_script_sha256: Some("abc123".to_string()),
            }
        );
    }

    #[test]
    fn the_start_script_is_found_by_node_twos_file_name() {
        let set = HostLaunchScriptSet {
            host_id: "h".to_string(),
            scripts: vec![a_cached_script()],
        };
        assert_eq!(
            cached_start_script(&set).map(|script| script.sha256.as_str()),
            Some("abc123")
        );
        let empty = HostLaunchScriptSet {
            host_id: "h".to_string(),
            scripts: Vec::new(),
        };
        assert_eq!(cached_start_script(&empty), None);
    }

    #[test]
    fn the_roster_suffix_leaves_out_the_daemon_instance_id() {
        assert_eq!(
            roster_host_id_suffix(&tddy_core::SessionTarget::ssh("builder")),
            Some("/ssh/builder".to_string())
        );
        assert_eq!(
            roster_host_id_suffix(&tddy_core::SessionTarget::coder("acc", "owner", "ws")),
            Some("/coder/acc/owner/ws".to_string())
        );
        assert_eq!(
            roster_host_id_suffix(&tddy_core::SessionTarget::ssh("   ")),
            None
        );
    }

    /// Cached launch scripts held in memory, or a file that cannot be read.
    #[derive(Default)]
    struct HeldScripts {
        hosts: std::sync::Mutex<Vec<HostLaunchScriptSet>>,
        unreadable: Option<String>,
    }

    impl HeldScripts {
        /// Cache `body` as the start script of `host_id`.
        fn cache(&self, host_id: &str, body: &str) {
            self.hosts.lock().unwrap().push(HostLaunchScriptSet {
                host_id: host_id.to_string(),
                scripts: vec![HostLaunchScript {
                    name: START_SCRIPT_NAME.to_string(),
                    body: body.to_string(),
                    sha256: tddy_host_roster_scripts::launch_script_sha256(body),
                    updated_unix_ms: 1,
                    installed_sha256: None,
                }],
            });
        }

        fn read<T>(&self, held: T) -> Result<T, RosterError> {
            match &self.unreadable {
                Some(why) => Err(RosterError::Store(why.clone())),
                None => Ok(held),
            }
        }
    }

    impl CachedLaunchScripts for HeldScripts {
        fn host_scripts(
            &self,
            _tddy_home: &std::path::Path,
        ) -> Result<Vec<HostLaunchScriptSet>, RosterError> {
            self.read(self.hosts.lock().unwrap().clone())
        }

        fn worktree_scripts(
            &self,
            _tddy_home: &std::path::Path,
        ) -> Result<Vec<WorktreeLaunchScriptSet>, RosterError> {
            self.read(Vec::new())
        }
    }

    const TDDY_HOME: &str = "/home/ada/.tddy";

    #[test]
    fn the_gate_reads_the_host_level_store_for_any_session() {
        // Given a start script cached for a host in the tddy home
        let store = HeldScripts::default();
        let home = std::path::Path::new(TDDY_HOME);
        let target = tddy_core::SessionTarget::ssh("builder");
        assert_eq!(
            gate_for_launch(Some(&store), home, "child-1", Some(&target), false),
            Ok(TargetLaunchGate::LegacyUntailored),
            "nothing is cached yet"
        );
        store.cache("local/ssh/builder", "#!/bin/sh");

        // When sessions that never cached anything are gated on that host
        let gates = ["child-1", "child-2"]
            .map(|session| gate_for_launch(Some(&store), home, session, Some(&target), false));

        // Then each takes the one call, uninstalled as recorded
        let one_call = Ok(TargetLaunchGate::OneCall {
            expected_script_sha256: tddy_host_roster_scripts::launch_script_sha256("#!/bin/sh"),
            installed_script_sha256: None,
        });
        assert_eq!(gates, [one_call.clone(), one_call]);
    }

    #[test]
    fn legacy_connect_wins_over_a_cached_script() {
        // Given a start script cached for a host
        let store = HeldScripts::default();
        let home = std::path::Path::new(TDDY_HOME);
        store.cache("local/ssh/builder", "x");

        // When a launch there sets legacy_connect
        let gate = gate_for_launch(
            Some(&store),
            home,
            "child-1",
            Some(&tddy_core::SessionTarget::ssh("builder")),
            true,
        );

        // Then it takes the many-call path
        assert_eq!(gate, Ok(TargetLaunchGate::LegacyExplicit));
    }

    #[test]
    fn another_hosts_script_does_not_engage_the_gate() {
        // Given a start script cached for one host
        let store = HeldScripts::default();
        let home = std::path::Path::new(TDDY_HOME);
        store.cache("local/ssh/builder", "x");

        // When a launch on another host is gated
        let gate = gate_for_launch(
            Some(&store),
            home,
            "child-1",
            Some(&tddy_core::SessionTarget::ssh("other")),
            false,
        );

        // Then it stays on the many-call path
        assert_eq!(gate, Ok(TargetLaunchGate::LegacyUntailored));
    }

    #[test]
    fn a_corrupt_store_fails_the_gate_naming_the_file() {
        // Given a launch scripts file that does not parse
        let home = std::path::Path::new(TDDY_HOME);
        let store = HeldScripts {
            unreadable: Some(format!(
                "parse {TDDY_HOME}/hosts/launch-scripts.yaml: did not find expected node content"
            )),
            ..HeldScripts::default()
        };

        // When a launch on a target is gated, and its worktree scripts are read
        let target = tddy_core::SessionTarget::ssh("builder");
        let gate = gate_for_launch(Some(&store), home, "child-1", Some(&target), false);
        let worktree =
            worktree_scripts_for_launch(Some(&store), home, Some(&target), "https://h/org/repo");

        // Then both are errors naming the file, never the many-call path or an empty set
        let gate_error = gate.expect_err("a corrupt store fails the gate");
        let worktree_error = worktree.expect_err("a corrupt store fails the worktree read");
        for error in [gate_error, worktree_error] {
            assert!(error.contains("launch-scripts.yaml"), "{error}");
        }
    }

    #[test]
    fn a_launch_on_a_target_with_no_launch_scripts_is_refused_by_name() {
        // Given a session host that was given no launch scripts
        let home = std::path::Path::new(TDDY_HOME);
        let target = tddy_core::SessionTarget::ssh("builder");

        // When a launch on a target asks for its start script and its worktree scripts
        let gate = gate_for_launch(None, home, "child-1", Some(&target), false);
        let worktree = worktree_scripts_for_launch(None, home, Some(&target), "https://h/org/repo");

        // Then both are refused naming what is missing
        let refused = "this session host was given no launch scripts".to_string();
        assert_eq!(gate, Err(refused.clone()));
        assert_eq!(worktree, Err(refused));
    }

    #[test]
    fn a_launch_that_reads_no_scripts_asks_for_none() {
        // Given a session host that was given no launch scripts
        let home = std::path::Path::new(TDDY_HOME);
        let target = tddy_core::SessionTarget::ssh("builder");

        // When a local launch and a legacy_connect launch are gated
        let local = gate_for_launch(None, home, "child-1", None, false);
        let legacy = gate_for_launch(None, home, "child-1", Some(&target), true);

        // Then neither is refused
        assert_eq!(local, Ok(TargetLaunchGate::LegacyUntailored));
        assert_eq!(legacy, Ok(TargetLaunchGate::LegacyExplicit));
    }

    #[test]
    fn a_tddy_home_is_two_levels_above_a_session_dir_and_never_guessed() {
        assert_eq!(
            tddy_home_of_session_dir(std::path::Path::new("/home/ada/.tddy/sessions/s1")),
            Ok(std::path::PathBuf::from("/home/ada/.tddy"))
        );
        for odd in ["s1", "sessions/s1", "/home/ada/.tddy/elsewhere/s1"] {
            assert!(
                tddy_home_of_session_dir(std::path::Path::new(odd)).is_err(),
                "{odd} names no tddy home"
            );
        }
    }

    #[test]
    fn slot_files_travel_at_the_paths_the_agent_is_told_verbatim() {
        let files = manifest_files_of_slot_files(&[
            (
                std::path::PathBuf::from("/home/coder/work/tree/.tddy/prompt.md"),
                "build the thing\nwith a second line\n".as_bytes().to_vec(),
            ),
            (
                std::path::PathBuf::from("/home/coder/work/tree/.tddy/settings.json"),
                "{\"hooks\": true}".as_bytes().to_vec(),
            ),
        ])
        .expect("text slot files travel");
        assert_eq!(
            files,
            vec![
                ManifestFile {
                    path: "/home/coder/work/tree/.tddy/prompt.md".to_string(),
                    contents: "build the thing\nwith a second line\n".to_string(),
                    executable: false,
                },
                ManifestFile {
                    path: "/home/coder/work/tree/.tddy/settings.json".to_string(),
                    contents: "{\"hooks\": true}".to_string(),
                    executable: false,
                },
            ]
        );
    }

    #[test]
    fn a_slot_file_that_is_not_text_is_named_not_guessed() {
        let error = manifest_files_of_slot_files(&[(
            std::path::PathBuf::from("/home/coder/work/tree/.tddy/blob.bin"),
            vec![0xff, 0xfe, 0x00],
        )])
        .expect_err("binary cannot travel in the JSON manifest");
        assert!(error.contains("blob.bin"), "{error}");
    }

    #[test]
    fn the_pointer_travels_at_the_session_home_path_never_in_a_repo() {
        let worktree = std::path::Path::new("/home/coder/work/tree");
        let pointer = tddy_core::session_pointer::SessionPointer {
            socket: None,
            repo_dir: worktree.to_path_buf(),
            session_dir: None,
            remote: Default::default(),
            notify: Default::default(),
            owner: None,
        };
        let file = manifest_file_of_session_pointer("s1", "/home/coder", &pointer)
            .expect("the pointer travels");
        assert_eq!(
            file.path, "/home/coder/.tddy/sessions/s1/session.json",
            "{file:?}"
        );
        assert_eq!(
            serde_json::from_str::<tddy_core::session_pointer::SessionPointer>(&file.contents)
                .expect("the pointer reads back"),
            pointer
        );
    }

    #[test]
    fn the_wrapper_travels_executable_beside_the_session_home_pointer() {
        let wrapper =
            manifest_file_of_session_tools_wrapper("s1", "/home/coder", "/opt/tddy/tddy-tools");
        assert_eq!(
            wrapper.path, "/home/coder/.tddy/sessions/s1/bin/tddy-tools",
            "{wrapper:?}"
        );
        assert!(
            wrapper.executable,
            "the script installs the wrapper executable: {wrapper:?}"
        );
        assert!(
            wrapper.contents.starts_with("#!/bin/sh\n"),
            "the wrapper is a shell script: {:?}",
            wrapper.contents
        );
        assert!(
            wrapper.contents.contains("--session-file"),
            "the wrapper names the session file: {:?}",
            wrapper.contents
        );
        assert!(
            wrapper
                .contents
                .contains("'/home/coder/.tddy/sessions/s1/session.json'"),
            "the wrapper points at the session-home pointer: {:?}",
            wrapper.contents
        );
    }

    #[test]
    fn host_ids_match_the_session_sources_scheme() {
        assert_eq!(
            host_id_of_session_target("local", &tddy_core::SessionTarget::ssh("  alias  ")),
            Some("local/ssh/alias".to_string())
        );
        assert_eq!(
            host_id_of_session_target(
                "local",
                &tddy_core::SessionTarget::coder("acc", "owner", "ws")
            ),
            Some("local/coder/acc/owner/ws".to_string())
        );
        assert_eq!(
            host_id_of_session_target("local", &tddy_core::SessionTarget::ssh("   ")),
            None
        );
    }
}

/// What a one-call launch carries for its agent: the files the script places before the agent
/// starts, the argv it runs, and the environment the launch passes on purpose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetAgentPlan {
    /// The rendered slot files at the paths the agent is told, then the session files its argv
    /// names out of the session directory, at their worktree `.tddy/` copies.
    pub files: Vec<ManifestFile>,
    pub agent_argv: Vec<String>,
    /// The spec's `pass_env` values, the plan's own and the launch's — never the base set (`HOME`,
    /// `PATH`, `TMPDIR`), which is the target's, expanded there.
    pub environment: BTreeMap<String, String>,
}

/// Plan `agent`'s launch on a target for the one-call manifest, the way the legacy many-call path
/// plans it but written nowhere: the slot files are taken out before the plan can write them on
/// this host, the agent is the target's own (its bare command, found on the target's login
/// `PATH`), and `on_target` is set so a spec renders what only a start there needs (Cursor's
/// `--trust`). A daemon start and `tddy-session-driver` build their manifests through this one
/// function. The error is the reason alone; the caller names the session.
pub fn plan_target_agent(
    fs: &dyn tddy_fs_contract::Fs,
    agent: &crate::spec_launch::HostAgent,
    params: &tddy_actions_tools::TemplateParams,
    slots: &tddy_coding_agent_specs::slots::RenderedSlots,
    env: Vec<(String, String)>,
    session_dir: &std::path::Path,
    worktree_path: &std::path::Path,
) -> Result<TargetAgentPlan, String> {
    let mut render_slots = slots.clone();
    let slot_files = std::mem::take(&mut render_slots.files);
    let mut on_the_target = agent.clone();
    on_the_target.tool.binary = std::path::PathBuf::from(&agent.tool.command);
    let params = params.clone().with_flag("on_target", true);
    let mut plan = crate::spec_launch::plan_host_pty_on(fs, &on_the_target, &params, &render_slots)
        .map_err(|error| format!("its agent cannot be planned: {error}"))?;
    let mut files = manifest_files_of_slot_files(&slot_files)?;
    // A file the launch rendered into this session's directory (its appended system prompt) is
    // the target's to hold too: collected here — where the legacy path copies it onto the target
    // and rewrites the argv — so the script places it and the manifest's argv is what the agent
    // runs with there.
    files.extend(session_file_copies_for_manifest(
        fs,
        session_dir,
        worktree_path,
        &slot_files,
        &mut plan,
    )?);
    let mut passed = tddy_coding_agent_specs::passed_env(&agent.spec, std::env::vars_os());
    passed.extend(plan.env);
    passed.extend(env);
    Ok(TargetAgentPlan {
        files,
        agent_argv: plan.argv,
        environment: passed.into_iter().collect(),
    })
}

/// The session files a launch's argv names out of its session directory, as manifest files at
/// the target paths the legacy path copies them to (the worktree's `.tddy/`), with the plan's
/// argv rewritten to those copies. Mirrors `write_rendered_session_files`, but collects the
/// copies for the script instead of writing them through the port.
fn session_file_copies_for_manifest(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &std::path::Path,
    worktree: &std::path::Path,
    slot_files: &[(std::path::PathBuf, Vec<u8>)],
    plan: &mut crate::spec_launch::HostPtyPlan,
) -> Result<Vec<ManifestFile>, String> {
    let on_the_target = worktree.join(".tddy");
    let mut copies = Vec::new();
    for argument in &mut plan.argv {
        let path = std::path::Path::new(argument.as_str());
        let Ok(relative) = path.strip_prefix(session_dir) else {
            continue;
        };
        // `metadata_follow`, as before: `is_file` follows a link.
        if !matches!(fs.metadata_follow(path), Ok(m) if m.kind == tddy_fs_contract::FsKind::File)
            || slot_files.iter().any(|(written, _)| written == path)
        {
            continue;
        }
        let bytes = fs.read(path).map_err(|error| {
            format!(
                "the session file {} cannot be read: {error}",
                path.display()
            )
        })?;
        let contents = std::str::from_utf8(&bytes).map_err(|_| {
            format!(
                "the session file {} is not UTF-8: the one-call manifest carries text only",
                path.display()
            )
        })?;
        let target_path = on_the_target.join(relative).to_string_lossy().into_owned();
        copies.push(ManifestFile {
            path: target_path.clone(),
            contents: contents.to_string(),
            executable: false,
        });
        *argument = target_path;
    }
    Ok(copies)
}
