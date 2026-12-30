//! Slot renderers: what one launch of a coding agent adds to its argv and writes to disk, from its
//! [`CodingAgentSpec`]'s declared slots and the launch's tool set.
//!
//! Every renderer is pure except [`instructions`], which reads the files it prepends to. Nothing is
//! written here: the launcher writes [`RenderedSlots::files`] before it spawns the agent.

pub mod acp;
pub mod conversation;
pub mod cursor;
pub mod headless_mcp;
pub mod hooks;
pub mod instructions;
pub mod mcp;
pub mod tools;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tddy_agent_backend_hooks::claude_hooks::HookCommandParams;
use thiserror::Error;

use crate::spec::slot_shapes::McpSlot;
use crate::spec::slot_shapes::ToolSlot;
use crate::CodingAgentSpec;

/// The MCP server a launch registers with its agent (`tddy-tools --mcp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerCommand {
    /// The server's name in the registration (`tddy-tools`).
    pub name: String,
    pub command: PathBuf,
    pub args: Vec<String>,
    /// The server's `env` block; omitted from the registration when empty.
    pub env: BTreeMap<String, String>,
    /// The directory an inline registration starts the server in (`cwd`), where the session
    /// pointer it finds its session through lives (`#agent-tools 21/28`); no override when `None`.
    pub cwd: Option<PathBuf>,
}

/// What one launch fills the slots with.
pub struct SlotInputs<'a> {
    /// The agent's working directory: instruction files are read from it and the hooks adapter's
    /// file is written under it — a file adapter's own per-session path, as Claude's
    /// `.tddy/hooks/<session_id>/` is.
    pub workdir: PathBuf,
    /// Where a registration file (the MCP config) is written — a per-session directory.
    pub scratch_dir: PathBuf,
    /// The tool server to register; `None` registers nothing and adds no flag.
    pub mcp_server: Option<McpServerCommand>,
    /// Pre-approved tools, each passed with the `tool_allow` flag, in order.
    pub allowed_tools: Vec<String>,
    /// Withdrawn tools, each passed with the `tool_deny` flag, in order.
    pub denied_tools: Vec<String>,
    /// The MCP tool the agent asks before anything not pre-approved; `None` adds no flag.
    pub permission_prompt_tool: Option<String>,
    /// Prepended once to each declared instruction file that exists; `None` leaves them alone.
    pub preamble: Option<String>,
    /// Passed with the `append_system_prompt` flag; `None` adds no flag.
    pub append_system_prompt_file: Option<PathBuf>,
    /// The session the hooks report for; `None` writes no hooks file. Parameterised by the
    /// session, so a per-tab activity identity is a later parameter rather than a second writer
    /// (`docs/dev/todo/2026-10-24-claude-agent-tab-shares-session-hooks.md`).
    pub hooks: Option<HookCommandParams<'a>>,
    /// The agent's home on this launch — what `{home}` in a [`crate::McpSlot::Placed`] path
    /// resolves to: the jail's persistent home, or the host's `$HOME` (`#agent-tools 7/12`). `None`
    /// refuses a placed path that names `{home}` ([`SlotError::UnboundHome`]).
    pub home: Option<PathBuf>,
    /// Optional daemon session id for per-session overlay slots (`{session_id}` expansion) even when
    /// `hooks` is `None`.
    pub session_id: Option<String>,
}

/// What a launch adds: argv entries (spliced before the prompt) and files to write, each with its
/// bytes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RenderedSlots {
    pub argv_extra: Vec<String>,
    pub files: Vec<(PathBuf, Vec<u8>)>,
    /// Every file the MCP slot writes for this launch, in [`Self::files`]' order
    /// (`#agent-tools 9/12`): the registrations that belong to the launch's conversation and must
    /// go with it. A launcher records them in `headless/<conversation>/written-files`
    /// (`tddy_coding_subagent::launcher::record_written_files`) at plan time, so the close and the
    /// start-up sweep remove what is recorded — a worktree's `.cursor/mcp.json` included. Edits to
    /// existing files (an instruction file's preamble) are not listed: they are not the
    /// conversation's to remove.
    pub written: Vec<PathBuf>,
}

/// Why a slot could not be rendered.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SlotError {
    /// A spec's `hooks.adapter` names no adapter this build has.
    #[error("unknown hooks adapter {name}")]
    UnknownHooksAdapter { name: String },
    /// An instruction file exists but could not be read.
    #[error("instruction file {}: {message}", path.display())]
    Io { path: PathBuf, message: String },
    /// The launch has values for a slot the agent's spec declares `unsupported` — for example a
    /// list of tools to withdraw from an agent that cannot withdraw any. Refused, never dropped.
    #[error("{agent} cannot take {slot}: its spec declares it unsupported")]
    SlotUnsupported { agent: String, slot: String },
    /// The hooks adapter reports over the daemon's agent-tool socket and the launch gave it none.
    /// Refused rather than falling back to `daemon_url`, which on an embedded daemon answers every
    /// report with a 404 the hook swallows (`#agent-tools 7/12`).
    #[error(
        "hooks adapter {adapter} needs the daemon's agent-tool socket and the launch gave none"
    )]
    NoDaemonSocket { adapter: String },
    /// The launch passed hook params to an agent whose spec declares no hooks
    /// (`hooks: { adapter: unsupported }`, `#agent-tools 8/12`).
    #[error("the agent's spec declares no lifecycle hooks, and the launch passed hook params")]
    HooksUnsupported,
    /// A placed registration path names `{home}` and the launch bound no home.
    #[error("{path} names {{home}} and the launch bound no home")]
    UnboundHome { path: String },
    /// An overlay path names `{session_id}` and the launch bound no session id.
    #[error("{path} names {{session_id}} and the launch bound no session id")]
    UnboundSessionId { path: String },
}

/// Every slot of `spec` filled from `inputs`. `argv_extra` is ordered: the append-system-prompt
/// flag, the allow flags, the deny flags, the permission-prompt flag, the MCP flag — the order the
/// hand-built launch used.
pub fn render(
    fs: &dyn tddy_fs_contract::Fs,
    spec: &CodingAgentSpec,
    inputs: &SlotInputs<'_>,
) -> Result<RenderedSlots, SlotError> {
    let agent = &spec.agent;
    let mut rendered = RenderedSlots::default();

    render_instructions_slot(fs, agent, inputs, &mut rendered)?;
    render_all_tool_slots(spec, inputs, &mut rendered)?;

    if let Some(server) = &inputs.mcp_server {
        render_mcp_slot(spec, inputs, server, &mut rendered)?;
    }
    if let Some(params) = &inputs.hooks {
        render_hooks_slot(
            fs,
            &agent.hooks.adapter,
            &inputs.workdir,
            params,
            &mut rendered,
        )?;
    }
    Ok(rendered)
}

fn effective_session_id<'a>(inputs: &'a SlotInputs<'a>) -> Option<&'a str> {
    inputs
        .session_id
        .as_deref()
        .or_else(|| inputs.hooks.as_ref().map(|params| params.session_id))
}

pub(crate) fn expand_overlay_dir_template(
    dir_template: &str,
    session_id: Option<&str>,
) -> Result<String, SlotError> {
    if !dir_template.contains("{session_id}") {
        return Ok(dir_template.to_string());
    }
    let sid = session_id
        .filter(|id| !id.trim().is_empty())
        .ok_or_else(|| SlotError::UnboundSessionId {
            path: dir_template.to_string(),
        })?;
    Ok(dir_template.replace("{session_id}", sid))
}

/// Push `[flag, value]` unless that exact adjacent pair is already present in `argv_extra`.
fn push_flag_pair_dedup(argv_extra: &mut Vec<String>, flag: &str, value: &str) {
    let already_present = argv_extra
        .windows(2)
        .any(|pair| pair[0] == flag && pair[1] == value);
    if !already_present {
        argv_extra.push(flag.to_string());
        argv_extra.push(value.to_string());
    }
}

fn render_instructions_slot(
    fs: &dyn tddy_fs_contract::Fs,
    agent: &crate::CodingAgentSection,
    inputs: &SlotInputs<'_>,
    rendered: &mut RenderedSlots,
) -> Result<(), SlotError> {
    if let Some(file) = &inputs.append_system_prompt_file {
        if let Some(slot) = &agent.instructions.append_system_prompt {
            rendered.argv_extra.push(slot.flag.clone());
            rendered
                .argv_extra
                .push(file.to_string_lossy().into_owned());
        } else if let Some(overlay) = &agent.instructions.overlay_file {
            let bytes = instructions::read_overlay_prompt_file_on(fs, file)?;
            let expanded =
                expand_overlay_dir_template(&overlay.dir_template, effective_session_id(inputs))?;
            let overlay_dir = inputs.workdir.join(expanded);
            push_flag_pair_dedup(
                &mut rendered.argv_extra,
                &overlay.add_dir_flag,
                &overlay_dir.to_string_lossy(),
            );
            rendered
                .files
                .push((overlay_dir.join(&overlay.file_relpath), bytes));
        }
    }
    if let Some(preamble) = &inputs.preamble {
        rendered
            .files
            .extend(instructions::render_instruction_files_on(
                fs,
                &agent.instructions,
                &inputs.workdir,
                preamble,
            )?);
        if let Some(rules_file) = &agent.instructions.rules_file {
            rendered.files.push(cursor::render_rules_file(
                &inputs.workdir,
                rules_file,
                preamble,
            ));
        }
    }
    Ok(())
}

/// The `hooks` slot: what the named adapter renders for `params` — a file to write, or argv
/// entries to splice into the launch.
fn render_hooks_slot(
    fs: &dyn tddy_fs_contract::Fs,
    adapter_name: &str,
    workdir: &Path,
    params: &HookCommandParams<'_>,
    rendered: &mut RenderedSlots,
) -> Result<(), SlotError> {
    let adapter = hooks::adapter(adapter_name)?;
    match adapter.try_render(workdir, params)? {
        hooks::RenderedHooks::File(path, bytes) => {
            let load_args = adapter.file_load_args(&path);
            if load_args.len() == 2 {
                push_flag_pair_dedup(&mut rendered.argv_extra, &load_args[0], &load_args[1]);
            } else {
                rendered.argv_extra.extend(load_args);
            }
            rendered.files.push((path, bytes));
        }
        hooks::RenderedHooks::Argv(mut argv) => {
            // Muse's one `-c hooks=` entry also carries the worktree's repo-bound
            // permission policy when it has one (#1361): muse has no `--hooks` flag,
            // and a second `-c hooks=` is refused as a clashing key.
            if adapter_name == hooks::MUSE_CONFIG_ARG {
                hooks::merge_repo_hooks(fs, workdir, &mut argv)?;
            }
            rendered.argv_extra.extend(argv);
        }
    }
    Ok(())
}

/// The `mcp` slot: refuse an `unsupported` slot, or render `server` into `rendered`.
fn render_mcp_slot(
    spec: &CodingAgentSpec,
    inputs: &SlotInputs<'_>,
    server: &McpServerCommand,
    rendered: &mut RenderedSlots,
) -> Result<(), SlotError> {
    if matches!(spec.agent.mcp, McpSlot::Unsupported) {
        return Err(SlotError::SlotUnsupported {
            agent: spec.id.clone(),
            slot: "mcp".to_string(),
        });
    }
    let resolved_slot;
    let mcp_slot = match &spec.agent.mcp {
        McpSlot::OverlayDir {
            dir_template,
            mcp_relpath,
            add_dir_flag,
            format,
        } => {
            resolved_slot = McpSlot::OverlayDir {
                dir_template: expand_overlay_dir_template(
                    dir_template,
                    effective_session_id(inputs),
                )?,
                mcp_relpath: mcp_relpath.clone(),
                add_dir_flag: add_dir_flag.clone(),
                format: *format,
            };
            &resolved_slot
        }
        other => other,
    };
    let (file, argv) = mcp::render_mcp(
        mcp_slot,
        server,
        &inputs.scratch_dir,
        &inputs.workdir,
        inputs.home.as_deref(),
    )?;
    if let Some(file) = file {
        rendered.written.push(file.0.clone());
        rendered.files.push(file);
    }
    if matches!(mcp_slot, McpSlot::OverlayDir { .. }) && argv.len() == 2 {
        push_flag_pair_dedup(&mut rendered.argv_extra, &argv[0], &argv[1]);
    } else {
        rendered.argv_extra.extend(argv);
    }
    Ok(())
}

struct SettingsPermissionsAccumulator {
    flag: String,
    filename: String,
    allow: Vec<String>,
    deny: Vec<String>,
}

fn accumulate_settings_permissions(
    acc: &mut Vec<SettingsPermissionsAccumulator>,
    flag: &str,
    filename: &str,
    is_allow: bool,
    values: &[String],
) {
    let entry = match acc
        .iter_mut()
        .find(|entry| entry.flag == flag && entry.filename == filename)
    {
        Some(existing) => existing,
        None => {
            acc.push(SettingsPermissionsAccumulator {
                flag: flag.to_string(),
                filename: filename.to_string(),
                allow: Vec::new(),
                deny: Vec::new(),
            });
            acc.last_mut().expect("just pushed")
        }
    };
    if is_allow {
        entry.allow.extend(values.iter().cloned());
    } else {
        entry.deny.extend(values.iter().cloned());
    }
}

fn render_all_tool_slots(
    spec: &CodingAgentSpec,
    inputs: &SlotInputs<'_>,
    rendered: &mut RenderedSlots,
) -> Result<(), SlotError> {
    let agent = &spec.agent;
    let prompt_tool: Vec<String> = inputs.permission_prompt_tool.iter().cloned().collect();
    let mut settings_files: Vec<SettingsPermissionsAccumulator> = Vec::new();

    for (slot_name, slot, values) in [
        ("tool_allow", &agent.tool_allow, &inputs.allowed_tools),
        ("tool_deny", &agent.tool_deny, &inputs.denied_tools),
        ("permission_prompt", &agent.permission_prompt, &prompt_tool),
    ] {
        match slot {
            ToolSlot::SettingsPermissions {
                settings_permissions,
            } => {
                if values.is_empty() {
                    continue;
                }
                if slot_name == "permission_prompt" {
                    return Err(SlotError::SlotUnsupported {
                        agent: spec.id.clone(),
                        slot: slot_name.to_string(),
                    });
                }
                accumulate_settings_permissions(
                    &mut settings_files,
                    &settings_permissions.flag,
                    &settings_permissions.filename,
                    slot_name == "tool_allow",
                    values,
                );
            }
            other => {
                rendered
                    .argv_extra
                    .extend(render_tool_slot(spec, slot_name, other, values)?);
            }
        }
    }

    for entry in settings_files {
        let path = inputs.scratch_dir.join(&entry.filename);
        push_flag_pair_dedup(
            &mut rendered.argv_extra,
            &entry.flag,
            &path.to_string_lossy(),
        );
        rendered.files.push((
            path,
            tools::render_settings_permissions_json(&inputs.workdir, &entry.allow, &entry.deny),
        ));
    }
    Ok(())
}

/// `values` as `slot`'s flags; values for an `unsupported` slot are refused, never dropped.
fn render_tool_slot(
    spec: &CodingAgentSpec,
    slot_name: &str,
    slot: &ToolSlot,
    values: &[String],
) -> Result<Vec<String>, SlotError> {
    match slot {
        ToolSlot::Flag(flag) => Ok(tools::render_flag_per_value(flag, values)),
        ToolSlot::Unsupported(_) if values.is_empty() => Ok(Vec::new()),
        ToolSlot::Unsupported(_) => Err(SlotError::SlotUnsupported {
            agent: spec.id.clone(),
            slot: slot_name.to_string(),
        }),
        // An ACP deny slot takes no argv flag: its withdrawal is `acp::acp_withdrawal`'s. Values for
        // it are refused here, never dropped.
        ToolSlot::AcpMeta { .. } | ToolSlot::ConfigEnv { .. } if values.is_empty() => {
            Ok(Vec::new())
        }
        ToolSlot::AcpMeta { .. } | ToolSlot::ConfigEnv { .. } => Err(SlotError::SlotUnsupported {
            agent: spec.id.clone(),
            slot: slot_name.to_string(),
        }),
        ToolSlot::SettingsPermissions { .. } => unreachable!("handled by render_all_tool_slots"),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    use pretty_assertions::assert_eq;
    use tddy_actions::tool::{ArgvItem, RunSection, Transport};
    use tddy_agent_backend_hooks::claude_hooks::{build_claude_hooks_settings, HookCommandParams};

    use super::*;
    use crate::spec::argv::ModelsSection;
    use crate::spec::slot_shapes::FlagSlot;
    use crate::spec::slot_shapes::HooksSlot;
    use crate::spec::slot_shapes::InstructionsSlot;
    use crate::spec::slot_shapes::McpFormat;
    use crate::spec::slot_shapes::McpSlot;
    use crate::spec::slot_shapes::ToolSlot;
    use crate::spec::slot_shapes::Unsupported;
    use crate::CodingAgentSection;

    const PREAMBLE: &str = "## Managed Codebase\n\nThe real codebase is managed.";

    fn flag(flag: &str) -> FlagSlot {
        FlagSlot {
            flag: flag.to_string(),
        }
    }

    /// The slots `specs/claude.yaml` declares.
    fn a_claude_spec() -> CodingAgentSpec {
        CodingAgentSpec {
            id: "claude".to_string(),
            run: RunSection {
                transport: Transport::Pty,
                argv: vec![ArgvItem::Lit("{binary}".to_string())],
                env: BTreeMap::new(),
            },
            agent: CodingAgentSection {
                mcp: McpSlot::File {
                    flag: "--mcp-config".to_string(),
                    format: McpFormat::ClaudeMcpJson,
                    strict_flag: None,
                },
                tool_allow: ToolSlot::Flag(flag("--allowedTools")),
                tool_deny: ToolSlot::Flag(flag("--disallowedTools")),
                permission_prompt: ToolSlot::Flag(flag("--permission-prompt-tool")),
                instructions: InstructionsSlot {
                    files: vec![PathBuf::from("CLAUDE.md"), PathBuf::from("AGENTS.md")],
                    append_system_prompt: Some(flag("--append-system-prompt-file")),
                    rules_file: None,
                    overlay_file: None,
                },
                hooks: HooksSlot {
                    adapter: "claude-settings-local".to_string(),
                },
                models: ModelsSection {
                    default: "opus".to_string(),
                    curated: vec![crate::spec::argv::CuratedModel::Id("opus".to_string())],
                    list_command: None,
                    adapter: None,
                },
                context_globs: vec!["CLAUDE.md".to_string()],
                headless: None,
                route: None,
                resume: None,
                placements: crate::spec::route_slot::Placement::anywhere(),
                variants: BTreeMap::new(),
                acp: None,
                capabilities: Default::default(),
                answer_wait_secs: None,
                product: None,
                conversation: None,
                permission_modes: Vec::new(),
                usage: None,
                pass_env: Vec::new(),
                effort: None,
                turn_input: None,
                model_report: Vec::new(),
                home_dirs: Vec::new(),
                peer_name: None,
                activity: Default::default(),
            },
        }
    }

    /// Inputs that fill no slot, for `workdir` and `scratch_dir`.
    fn no_inputs<'a>(workdir: &Path, scratch_dir: &Path) -> SlotInputs<'a> {
        SlotInputs {
            workdir: workdir.to_path_buf(),
            scratch_dir: scratch_dir.to_path_buf(),
            mcp_server: None,
            allowed_tools: Vec::new(),
            denied_tools: Vec::new(),
            permission_prompt_tool: None,
            preamble: None,
            append_system_prompt_file: None,
            hooks: None,
            home: None,
            session_id: None,
        }
    }

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_mcp_file_has_the_claude_mcp_json_shape_for_the_given_server_command() {
        // Given
        let workdir = tempfile::tempdir().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let inputs = SlotInputs {
            mcp_server: Some(McpServerCommand {
                name: "tddy-tools".to_string(),
                command: PathBuf::from("/opt/tddy/bin/tddy-tools"),
                args: strings(&["--mcp"]),
                env: BTreeMap::from([("RUST_LOG".to_string(), "info".to_string())]),
                cwd: None,
            }),
            ..no_inputs(workdir.path(), scratch.path())
        };

        // When
        let rendered = render(&tddy_fs_testing::DiskFs, &a_claude_spec(), &inputs);

        // Then
        let config_path = scratch.path().join("claude-mcp-config.json");
        let expected_config = serde_json::json!({
            "mcpServers": {
                "tddy-tools": {
                    "command": "/opt/tddy/bin/tddy-tools",
                    "args": ["--mcp"],
                    "env": { "RUST_LOG": "info" },
                }
            }
        });
        assert_eq!(
            rendered,
            Ok(RenderedSlots {
                argv_extra: vec![
                    "--mcp-config".to_string(),
                    config_path.to_string_lossy().into_owned(),
                ],
                files: vec![(
                    config_path.clone(),
                    expected_config.to_string().into_bytes()
                )],
                written: vec![config_path],
            })
        );
    }

    #[test]
    fn allow_deny_and_permission_prompt_render_one_flag_before_each_value_in_order() {
        // Given
        let workdir = tempfile::tempdir().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let inputs = SlotInputs {
            allowed_tools: strings(&["mcp__tddy-tools__Read", "AskUserQuestion"]),
            denied_tools: strings(&["Bash", "Edit"]),
            permission_prompt_tool: Some("mcp__tddy-tools__approval_prompt".to_string()),
            ..no_inputs(workdir.path(), scratch.path())
        };

        // When
        let rendered = render(&tddy_fs_testing::DiskFs, &a_claude_spec(), &inputs);

        // Then
        assert_eq!(
            rendered,
            Ok(RenderedSlots {
                argv_extra: strings(&[
                    "--allowedTools",
                    "mcp__tddy-tools__Read",
                    "--allowedTools",
                    "AskUserQuestion",
                    "--disallowedTools",
                    "Bash",
                    "--disallowedTools",
                    "Edit",
                    "--permission-prompt-tool",
                    "mcp__tddy-tools__approval_prompt",
                ]),
                files: Vec::new(),
                written: Vec::new(),
            })
        );
    }

    #[test]
    fn the_append_system_prompt_file_renders_its_flag_before_the_tool_flags() {
        // Given
        let workdir = tempfile::tempdir().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let inputs = SlotInputs {
            append_system_prompt_file: Some(PathBuf::from(
                "/sessions/0190-a/agent-system-prompt.md",
            )),
            allowed_tools: strings(&["Read"]),
            ..no_inputs(workdir.path(), scratch.path())
        };

        // When
        let rendered = render(&tddy_fs_testing::DiskFs, &a_claude_spec(), &inputs);

        // Then
        assert_eq!(
            rendered.map(|slots| slots.argv_extra),
            Ok(strings(&[
                "--append-system-prompt-file",
                "/sessions/0190-a/agent-system-prompt.md",
                "--allowedTools",
                "Read",
            ]))
        );
    }

    #[test]
    fn the_preamble_is_prepended_to_each_declared_instruction_file_that_exists() {
        // Given — CLAUDE.md exists, AGENTS.md does not
        let workdir = tempfile::tempdir().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        std::fs::write(workdir.path().join("CLAUDE.md"), "Original instructions.\n").unwrap();
        let inputs = SlotInputs {
            preamble: Some(PREAMBLE.to_string()),
            ..no_inputs(workdir.path(), scratch.path())
        };

        // When
        let rendered = render(&tddy_fs_testing::DiskFs, &a_claude_spec(), &inputs);

        // Then
        assert_eq!(
            rendered,
            Ok(RenderedSlots {
                argv_extra: Vec::new(),
                files: vec![(
                    workdir.path().join("CLAUDE.md"),
                    format!("{PREAMBLE}\n\nOriginal instructions.\n").into_bytes(),
                )],
                written: Vec::new(),
            })
        );
    }

    #[test]
    fn rendering_the_instructions_over_their_own_output_prepends_nothing_more() {
        // Given — a CLAUDE.md a previous launch already composed
        let workdir = tempfile::tempdir().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let composed = format!("{PREAMBLE}\n\nOriginal instructions.\n");
        std::fs::write(workdir.path().join("CLAUDE.md"), &composed).unwrap();
        let inputs = SlotInputs {
            preamble: Some(PREAMBLE.to_string()),
            ..no_inputs(workdir.path(), scratch.path())
        };

        // When
        let rendered = render(&tddy_fs_testing::DiskFs, &a_claude_spec(), &inputs);

        // Then
        assert_eq!(
            rendered.map(|slots| slots.files),
            Ok(vec![(
                workdir.path().join("CLAUDE.md"),
                composed.into_bytes()
            )])
        );
    }

    #[test]
    fn the_hooks_slot_writes_the_settings_its_adapter_renders_for_the_session() {
        // Given
        let workdir = tempfile::tempdir().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let params = HookCommandParams {
            tddy_tools_path: "/opt/tddy/bin/tddy-tools",
            daemon_url: "http://127.0.0.1:8899",
            session_id: "0190-a",
            os_user: "dev",
            hook_token: "token-1",
            daemon_socket: None,
            answer_wait_secs: 300,
            remote_log: None,
            route_env: &[],
            orchestrator_guard: false,
        };
        let expected = serde_json::to_string_pretty(&build_claude_hooks_settings(&params)).unwrap();
        let inputs = SlotInputs {
            hooks: Some(params),
            ..no_inputs(workdir.path(), scratch.path())
        };

        // When
        let rendered = render(&tddy_fs_testing::DiskFs, &a_claude_spec(), &inputs);

        // Then the session's own hooks file is written, and the launch loads it
        let hooks_file = workdir
            .path()
            .join(".tddy/hooks/0190-a/claude-settings.json");
        assert_eq!(
            rendered.map(|slots| (slots.files, slots.argv_extra)),
            Ok((
                vec![(hooks_file.clone(), expected.into_bytes())],
                vec![
                    "--settings".to_string(),
                    hooks_file.to_string_lossy().into_owned()
                ],
            ))
        );
    }

    /// An agent that cannot withdraw its native tools declares `tool_deny: unsupported`; a launch
    /// that asks it to withdraw some anyway is refused by name, never rendered without them.
    #[test]
    fn denied_tools_for_an_agent_whose_tool_deny_is_unsupported_are_refused() {
        // Given
        let dir = tempfile::tempdir().unwrap();
        let mut spec = a_claude_spec();
        spec.agent.tool_deny = ToolSlot::Unsupported(Unsupported::Unsupported);
        let mut inputs = no_inputs(dir.path(), dir.path());
        inputs.denied_tools = strings(&["Bash"]);

        // When
        let refused = render(&tddy_fs_testing::DiskFs, &spec, &inputs).unwrap_err();

        // Then
        assert_eq!(
            refused,
            SlotError::SlotUnsupported {
                agent: "claude".to_string(),
                slot: "tool_deny".to_string(),
            }
        );
    }

    /// The positive control: with nothing to withdraw, an `unsupported` deny slot renders no flag.
    #[test]
    fn an_unsupported_tool_deny_with_nothing_to_withdraw_renders_no_deny_flag() {
        // Given
        let dir = tempfile::tempdir().unwrap();
        let mut spec = a_claude_spec();
        spec.agent.tool_deny = ToolSlot::Unsupported(Unsupported::Unsupported);

        // When
        let rendered = render(
            &tddy_fs_testing::DiskFs,
            &spec,
            &no_inputs(dir.path(), dir.path()),
        )
        .unwrap();

        // Then
        assert_eq!(rendered.argv_extra, Vec::<String>::new());
    }

    /// An agent that registers no MCP server declares `mcp: unsupported`; a launch that hands it a
    /// tool server is refused by name, never started without the server it was promised.
    #[test]
    fn a_tool_server_for_an_agent_whose_mcp_is_unsupported_is_refused() {
        // Given
        let dir = tempfile::tempdir().unwrap();
        let mut spec = a_claude_spec();
        spec.agent.mcp = McpSlot::Unsupported;
        let mut inputs = no_inputs(dir.path(), dir.path());
        inputs.mcp_server = Some(McpServerCommand {
            name: "tddy-tools".to_string(),
            command: PathBuf::from("/opt/tddy/bin/tddy-tools"),
            args: strings(&["--mcp"]),
            env: BTreeMap::new(),
            cwd: None,
        });

        // When
        let refused = render(&tddy_fs_testing::DiskFs, &spec, &inputs).unwrap_err();

        // Then
        assert_eq!(
            refused,
            SlotError::SlotUnsupported {
                agent: "claude".to_string(),
                slot: "mcp".to_string(),
            }
        );
    }

    /// The positive control: with no tool server to register, an `unsupported` mcp slot renders
    /// neither a registration file nor a flag.
    #[test]
    fn an_unsupported_mcp_slot_with_no_tool_server_renders_nothing() {
        // Given
        let dir = tempfile::tempdir().unwrap();
        let mut spec = a_claude_spec();
        spec.agent.mcp = McpSlot::Unsupported;

        // When
        let rendered = render(
            &tddy_fs_testing::DiskFs,
            &spec,
            &no_inputs(dir.path(), dir.path()),
        )
        .unwrap();

        // Then
        assert_eq!(rendered, RenderedSlots::default());
    }

    /// Hooks an adapter delivers as argv (Muse's `-c hooks=…`) land in `argv_extra` and
    /// write no file.
    #[test]
    fn hook_params_for_an_argv_hooks_adapter_render_argv_and_no_file() {
        // Given
        let dir = tempfile::tempdir().unwrap();
        let mut spec = a_claude_spec();
        spec.agent.hooks = HooksSlot {
            adapter: "muse-config-arg".to_string(),
        };
        let params = HookCommandParams {
            tddy_tools_path: "/opt/tddy/bin/tddy-tools",
            daemon_url: "http://127.0.0.1:8899",
            session_id: "0190-a",
            os_user: "dev",
            hook_token: "token-1",
            daemon_socket: Some("/var/folders/xy/T/tddy-agent-tools-1a2b.sock"),
            answer_wait_secs: 300,
            remote_log: None,
            route_env: &[],
            orchestrator_guard: false,
        };
        let inputs = SlotInputs {
            hooks: Some(params),
            ..no_inputs(dir.path(), dir.path())
        };

        // When
        let rendered = render(&tddy_fs_testing::DiskFs, &spec, &inputs).expect("argv hooks render");

        // Then
        assert!(rendered.files.is_empty(), "argv hooks write no file");
        assert_eq!(rendered.argv_extra.len(), 2);
        assert_eq!(rendered.argv_extra[0], "-c");
        assert!(
            rendered.argv_extra[1].starts_with("hooks={"),
            "the second entry carries the hooks map: {}",
            rendered.argv_extra[1]
        );
    }

    /// An agent whose hooks are `unsupported` refuses hook params instead of writing no hooks file
    /// and reporting nothing (`#agent-tools 8/12`).
    #[test]
    fn hook_params_for_an_agent_whose_hooks_are_unsupported_are_refused() {
        // Given
        let dir = tempfile::tempdir().unwrap();
        let mut spec = a_claude_spec();
        spec.agent.hooks = HooksSlot {
            adapter: "unsupported".to_string(),
        };
        let params = HookCommandParams {
            tddy_tools_path: "/opt/tddy/bin/tddy-tools",
            daemon_url: "http://127.0.0.1:8899",
            session_id: "0190-a",
            os_user: "dev",
            hook_token: "token-1",
            daemon_socket: None,
            answer_wait_secs: 300,
            remote_log: None,
            route_env: &[],
            orchestrator_guard: false,
        };
        let inputs = SlotInputs {
            hooks: Some(params),
            ..no_inputs(dir.path(), dir.path())
        };

        // When
        let refused = render(&tddy_fs_testing::DiskFs, &spec, &inputs);

        // Then
        assert_eq!(refused, Err(SlotError::HooksUnsupported));
    }

    #[test]
    fn overlay_instructions_writes_agents_md_and_deduplicates_add_dir() {
        // Given
        let dir = tempfile::tempdir().unwrap();
        let workdir = dir.path().join("worktree");
        let prompt_path = dir.path().join("role-prompt.md");
        std::fs::write(&prompt_path, "Follow managed workflow.\n").unwrap();
        let spec = crate::embedded_spec("antigravity").expect("antigravity is built in");
        let inputs = SlotInputs {
            append_system_prompt_file: Some(prompt_path),
            session_id: Some("sess-u1".to_string()),
            ..no_inputs(&workdir, dir.path())
        };

        // When
        let rendered =
            render(&tddy_fs_testing::DiskFs, &spec, &inputs).expect("antigravity overlay renders");

        // Then
        let overlay_dir = workdir.join(".tddy/agy/sess-u1");
        assert_eq!(
            rendered.argv_extra,
            vec![
                "--add-dir".to_string(),
                overlay_dir.to_string_lossy().into_owned(),
            ]
        );
        assert_eq!(
            rendered.files,
            vec![(
                overlay_dir.join("AGENTS.md"),
                b"Follow managed workflow.\n".to_vec(),
            )]
        );
    }

    #[test]
    fn overlay_slot_naming_session_id_is_refused_when_unbound() {
        // Given
        let dir = tempfile::tempdir().unwrap();
        let workdir = dir.path().join("worktree");
        let prompt_path = dir.path().join("role-prompt.md");
        std::fs::write(&prompt_path, "Follow managed workflow.\n").unwrap();
        let spec = crate::embedded_spec("antigravity").expect("antigravity is built in");
        let inputs = SlotInputs {
            append_system_prompt_file: Some(prompt_path),
            session_id: None,
            ..no_inputs(&workdir, dir.path())
        };

        // When
        let refused = render(&tddy_fs_testing::DiskFs, &spec, &inputs);

        // Then
        assert_eq!(
            refused,
            Err(SlotError::UnboundSessionId {
                path: ".tddy/agy/{session_id}".to_string(),
            })
        );
    }
}
