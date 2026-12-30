//! Cursor's slots (`#agent-tools 7/12`): the `cursor-mcp-json` registration placed in the agent's
//! home, the managed-workflow rules file, and the `cursor-hooks-json` hooks adapter.
//!
//! PRD: `docs/ft/daemon/cursor-cli-session.md`.
//!
//! The hooks adapter reports over the daemon's agent-tool socket and nothing else: on the host it
//! is the socket the daemon serves co-located agents on, and in a jail the in-jail
//! `tddy-tools session-hook` reaches the daemon over the tool-IPC bridge instead. Params without a
//! socket are refused ([`SlotError::NoDaemonSocket`]) — the silent `daemon_url` fallback is what
//! made every desktop Cursor hook a swallowed 404.

use std::path::{Path, PathBuf};

use tddy_agent_backend_hooks::claude_hooks::HookCommandParams;

use super::hooks::{HooksAdapter, RenderedHooks};
use super::mcp::mcp_servers_json;
use super::{McpServerCommand, SlotError};

/// [`CursorHooksJson`]'s name.
pub const CURSOR_HOOKS_JSON: &str = "cursor-hooks-json";

/// Where Cursor reads its lifecycle hooks, relative to the agent's working directory.
pub const CURSOR_HOOKS_FILE: &str = ".cursor/hooks.json";

/// Cursor Agent's `<workdir>/.cursor/hooks.json`, each event wired to
/// `tddy-tools session-hook --daemon-socket <socket>`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CursorHooksJson;

impl HooksAdapter for CursorHooksJson {
    fn name(&self) -> &'static str {
        CURSOR_HOOKS_JSON
    }

    /// Reached only through [`HooksAdapter::try_render`]: params without a daemon socket have no
    /// rendering, and a direct call with them panics naming the refusal.
    fn installed_events(&self) -> &'static [&'static str] {
        tddy_agent_backend_hooks::cursor_hooks::CURSOR_HOOK_EVENTS
    }

    fn render(&self, workdir: &Path, params: &HookCommandParams<'_>) -> (PathBuf, Vec<u8>) {
        match self
            .try_render(workdir, params)
            .unwrap_or_else(|refusal| panic!("{refusal}"))
        {
            RenderedHooks::File(path, bytes) => (path, bytes),
            RenderedHooks::Argv(_) => {
                unreachable!("the cursor adapter renders a file, never argv")
            }
        }
    }

    fn try_render(
        &self,
        workdir: &Path,
        params: &HookCommandParams<'_>,
    ) -> Result<RenderedHooks, SlotError> {
        render_cursor_hooks_json(workdir, params)
    }
}

/// `<workdir>/`[`CURSOR_HOOKS_FILE`] for `params`, pretty-printed: every installed Cursor
/// event (see `tddy_agent_backend_hooks::cursor_hooks::CURSOR_HOOK_EVENTS`), each one command that
/// reports over `params.daemon_socket`. `params` without a socket is
/// [`SlotError::NoDaemonSocket`].
pub fn render_cursor_hooks_json(
    workdir: &Path,
    params: &HookCommandParams<'_>,
) -> Result<RenderedHooks, SlotError> {
    if params.remote_log.is_none() && params.daemon_socket.is_none() {
        return Err(SlotError::NoDaemonSocket {
            adapter: CURSOR_HOOKS_JSON.to_string(),
        });
    }
    let settings = tddy_agent_backend_hooks::build_cursor_hooks_settings(params);
    // `{:#}` is `serde_json`'s pretty form, and unlike `to_string_pretty` cannot fail.
    //
    // Every `/` leaves here escaped as `\/`: Cursor Agent CLI reads this file through
    // `parseJSONC`, which strips `//.*$` and `/\*…\*/` blind to string literals, so one
    // `--daemon http://…` (or any `/` before a later `*/`) would cut a command's string and
    // fail the whole file — and Cursor would run the session with no project hooks at all.
    // `\/` is valid JSON parsing back to `/`, and no `/` in the serialized output stands
    // outside a string, so the replace cannot touch the JSON syntax itself.
    Ok(RenderedHooks::File(
        workdir.join(CURSOR_HOOKS_FILE),
        format!("{settings:#}").replace('/', "\\/").into_bytes(),
    ))
}

/// The `cursor-mcp-json` registration of `server` at `path`: `{"mcpServers": {name: {command,
/// args, env?}}}`, compact, `env` omitted when empty — the bytes the runner's
/// `write_cursor_mcp_config` writes today.
pub fn render_cursor_mcp_json(server: &McpServerCommand, path: &Path) -> (PathBuf, Vec<u8>) {
    (
        path.to_path_buf(),
        mcp_servers_json(server).to_string().into_bytes(),
    )
}

/// A placed registration `path` with `{home}` replaced by `home`; a path naming `{home}` with no
/// home bound is [`SlotError::UnboundHome`].
pub fn placed_path(path: &str, home: Option<&Path>) -> Result<PathBuf, SlotError> {
    if !path.contains("{home}") {
        return Ok(PathBuf::from(path));
    }
    let home = home.ok_or_else(|| SlotError::UnboundHome {
        path: path.to_string(),
    })?;
    Ok(PathBuf::from(
        path.replace("{home}", &home.to_string_lossy()),
    ))
}

/// `<workdir>/<rules_file>` holding `preamble` and a final newline — written whole on every launch,
/// so a re-run replaces it rather than growing it.
pub fn render_rules_file(workdir: &Path, rules_file: &Path, preamble: &str) -> (PathBuf, Vec<u8>) {
    (
        workdir.join(rules_file),
        format!("{}\n", preamble.trim_end()).into_bytes(),
    )
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pretty_assertions::assert_eq;

    use super::*;

    const SOCKET: &str = "/var/folders/xy/T/tddy-agent-tools-1a2b.sock";

    fn hook_params(daemon_socket: Option<&'static str>) -> HookCommandParams<'static> {
        HookCommandParams {
            tddy_tools_path: "/opt/tddy/bin/tddy-tools",
            daemon_url: "http://127.0.0.1:8899",
            session_id: "0190-c",
            os_user: "dev",
            hook_token: "token-c",
            daemon_socket,
            answer_wait_secs: 120,
            remote_log: None,
            route_env: &[],
            orchestrator_guard: false,
        }
    }

    /// The `session-hook` command every Cursor event runs, reporting over [`SOCKET`].
    fn the_socket_hook_command() -> String {
        format!(
            "'/opt/tddy/bin/tddy-tools' session-hook --session 0190-c --daemon http://127.0.0.1:8899 --daemon-socket '{SOCKET}' --os-user dev --hook-token token-c"
        )
    }

    #[test]
    fn the_cursor_mcp_json_registers_the_server_command_at_the_placed_path() {
        // Given
        let server = McpServerCommand {
            name: "tddy-tools".to_string(),
            command: PathBuf::from("/opt/tddy/bin/tddy-tools"),
            args: vec!["--mcp".to_string()],
            env: BTreeMap::from([("TDDY_SESSION_ID".to_string(), "0190-c".to_string())]),
            cwd: None,
        };
        let path = PathBuf::from("/homes/cursor/.cursor/mcp.json");

        // When
        let rendered = render_cursor_mcp_json(&server, &path);

        // Then
        let expected = serde_json::json!({
            "mcpServers": {
                "tddy-tools": {
                    "command": "/opt/tddy/bin/tddy-tools",
                    "args": ["--mcp"],
                    "env": { "TDDY_SESSION_ID": "0190-c" },
                }
            }
        });
        assert_eq!(rendered, (path, expected.to_string().into_bytes()));
    }

    #[test]
    fn a_server_without_env_is_registered_without_an_env_block() {
        // Given
        let server = McpServerCommand {
            name: "tddy-tools".to_string(),
            command: PathBuf::from("/opt/tddy/bin/tddy-tools"),
            args: vec!["--mcp".to_string()],
            env: BTreeMap::new(),
            cwd: None,
        };
        let path = PathBuf::from("/homes/cursor/.cursor/mcp.json");

        // When
        let (_, bytes) = render_cursor_mcp_json(&server, &path);

        // Then — compared as JSON values: the order of an object's keys depends on whether `serde_json`
        // keeps insertion order, which another crate in the workspace turns on
        let rendered: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            rendered,
            serde_json::json!({
                "mcpServers": {
                    "tddy-tools": { "command": "/opt/tddy/bin/tddy-tools", "args": ["--mcp"] }
                }
            })
        );
    }

    #[test]
    fn a_placed_path_resolves_home_to_the_launchs_home() {
        // When
        let resolved = placed_path(
            "{home}/.cursor/mcp.json",
            Some(Path::new("/tddy/homes/cursor")),
        );

        // Then
        assert_eq!(
            resolved,
            Ok(PathBuf::from("/tddy/homes/cursor/.cursor/mcp.json"))
        );
    }

    #[test]
    fn a_placed_path_naming_home_is_refused_when_no_home_is_bound() {
        // When
        let refused = placed_path("{home}/.cursor/mcp.json", None);

        // Then
        assert_eq!(
            refused,
            Err(SlotError::UnboundHome {
                path: "{home}/.cursor/mcp.json".to_string(),
            })
        );
    }

    #[test]
    fn the_rules_file_holds_the_preamble_at_its_declared_path() {
        // Given
        let workdir = Path::new("/worktrees/0190-c");

        // When
        let rendered = render_rules_file(
            workdir,
            Path::new(".cursor/rules/tddy-managed-workflow.mdc"),
            "Managed workflow recipe: tdd",
        );

        // Then
        assert_eq!(
            rendered,
            (
                PathBuf::from("/worktrees/0190-c/.cursor/rules/tddy-managed-workflow.mdc"),
                b"Managed workflow recipe: tdd\n".to_vec(),
            )
        );
    }

    #[test]
    fn the_hooks_json_wires_every_cursor_event_to_a_session_hook_over_the_given_socket() {
        // Given
        let workdir = Path::new("/worktrees/0190-c");

        // When
        let rendered = render_cursor_hooks_json(workdir, &hook_params(Some(SOCKET)));

        // Then — every installed event runs the session-hook command, and every `/` in the
        // file is escaped as `\/`, so Cursor's string-blind comment strip cannot match.
        let command = serde_json::json!([{ "command": the_socket_hook_command() }]);
        let mut hooks = serde_json::Map::new();
        for event in tddy_agent_backend_hooks::cursor_hooks::CURSOR_HOOK_EVENTS {
            hooks.insert((*event).to_string(), command.clone());
        }
        let expected = serde_json::json!({ "version": 1, "hooks": hooks });
        assert_eq!(
            rendered,
            Ok(RenderedHooks::File(
                workdir.join(CURSOR_HOOKS_FILE),
                serde_json::to_string_pretty(&expected)
                    .unwrap()
                    .replace('/', "\\/")
                    .into_bytes(),
            ))
        );
    }

    /// Cursor Agent CLI's `parseJSONC` (`~/.local/share/cursor-agent/versions/*/5504.index.js`):
    /// it strips `//`-to-end-of-line and then `/*…*/` blocks, both blind to string literals, and
    /// only then `JSON.parse`s. Any `//` (or `/*`) inside a hook command — a `--daemon http://…`
    /// URL, a path — cuts the string there and the whole file fails to parse, so Cursor runs the
    /// session with no project hooks at all.
    fn cursor_parse_jsonc(text: &str) -> Result<serde_json::Value, serde_json::Error> {
        // `e.replace(/\/\/.*$/gm, "")`: from the first `//` on, each line is gone.
        let no_line_comments = text
            .lines()
            .map(|line| line.split("//").next().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n");
        // `.replace(/\/\*[\s\S]*?\*\//g, "")`: each `/*…*/` block is gone, non-greedy; an
        // unterminated `/*` matches nothing and stays, as under the regex.
        let mut stripped = String::with_capacity(no_line_comments.len());
        let mut rest = no_line_comments.as_str();
        while let Some(open) = rest.find("/*") {
            stripped.push_str(&rest[..open]);
            match rest[open + 2..].find("*/") {
                Some(close) => rest = &rest[open + 2 + close + 2..],
                None => {
                    stripped.push_str(&rest[open..]);
                    rest = "";
                }
            }
        }
        stripped.push_str(rest);
        serde_json::from_str(&stripped)
    }

    #[test]
    fn cursor_reads_the_rendered_hooks_file_through_its_comment_stripping_parser() {
        // Given — the hooks file as rendered for a host launch, daemon URL and all
        let workdir = Path::new("/worktrees/0190-c");
        let rendered =
            render_cursor_hooks_json(workdir, &hook_params(Some(SOCKET))).expect("renders");
        let RenderedHooks::File(_, bytes) = rendered else {
            panic!("the cursor adapter renders a file, never argv")
        };
        let text = String::from_utf8(bytes).expect("the rendered file is UTF-8");

        // When — Cursor reads it through parseJSONC
        let parsed = cursor_parse_jsonc(&text)
            .expect("Cursor's parseJSONC must still read the rendered hooks file");

        // Then — every installed event kept the session-hook command it was rendered with
        let expected_command = the_socket_hook_command();
        let hooks = parsed.get("hooks").and_then(|v| v.as_object());
        let hooks = hooks.expect("the stripped file still holds a hooks object");
        assert_eq!(
            hooks.len(),
            tddy_agent_backend_hooks::cursor_hooks::CURSOR_HOOK_EVENTS.len(),
            "no event may be lost to the comment strip"
        );
        for event in tddy_agent_backend_hooks::cursor_hooks::CURSOR_HOOK_EVENTS {
            assert_eq!(
                hooks
                    .get(*event)
                    .and_then(|entries| entries.get(0))
                    .and_then(|entry| entry.get("command"))
                    .and_then(|command| command.as_str()),
                Some(expected_command.as_str()),
                "event {event} must survive Cursor's comment strip with its command intact"
            );
        }
    }

    #[test]
    fn the_hooks_json_is_refused_without_a_daemon_socket_rather_than_reporting_to_the_daemon_url() {
        // When
        let refused = render_cursor_hooks_json(Path::new("/worktrees/0190-c"), &hook_params(None));

        // Then
        assert_eq!(
            refused,
            Err(SlotError::NoDaemonSocket {
                adapter: CURSOR_HOOKS_JSON.to_string(),
            })
        );
    }

    #[test]
    fn the_cursor_adapter_renders_through_try_render_and_refuses_the_same_params_there() {
        // When
        let rendered = (
            CursorHooksJson.try_render(Path::new("/w"), &hook_params(Some(SOCKET))),
            CursorHooksJson.try_render(Path::new("/w"), &hook_params(None)),
        );

        // Then
        assert_eq!(
            rendered,
            (
                render_cursor_hooks_json(Path::new("/w"), &hook_params(Some(SOCKET))),
                Err(SlotError::NoDaemonSocket {
                    adapter: CURSOR_HOOKS_JSON.to_string(),
                }),
            )
        );
    }
}
