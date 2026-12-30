//! Exec-catalog tool dispatch over a [`Shell`] whose kind is [`ShellKind::Remote`].
//!
//! Serves both SSH checkouts (`SshShell`) and supervised cross-user local checkouts
//! (`OsUserShell`): every file and shell operation travels through the `Shell` port rather than
//! touching the daemon's own process or filesystem.

use tddy_ssh_key_login_run::shell_single_quote;
use tddy_task_api::api::Tasks;
use tddy_toolcall_api::api::restructure::RESTRUCTURE_TOOL_NAMES;

use super::remote_path::contain_remote_path;
use super::Shell;
use crate::ToolOutcome;

/// Dispatch one exec-catalog tool through a remote [`Shell`].
pub(super) async fn execute_tool_on_remote_shell(
    shell: &dyn Shell,
    tool_name: &str,
    args_json: &str,
    tasks: &dyn Tasks,
    session_id: &str,
) -> ToolOutcome {
    let args: serde_json::Value = match serde_json::from_str(args_json) {
        Ok(v) => v,
        Err(e) => return ToolOutcome::err(format!("invalid args_json: {e}")),
    };

    let kind = format!("execute_tool:{tool_name}");
    let outcome = match tool_name {
        "Read" => remote_tool_read(shell, &args).await,
        "Write" => remote_tool_write(shell, &args).await,
        "StrReplace" => remote_tool_str_replace(shell, &args).await,
        "Delete" => remote_tool_delete(shell, &args).await,
        "Grep" => remote_tool_grep(shell, &args).await,
        "Glob" => remote_tool_glob(shell, &args).await,
        "Shell" => remote_tool_shell(shell, &args, tasks, session_id, &kind).await,
        "Await" => crate::shell_tool::tool_await(&args, tasks).await,
        "ReadLints" => ToolOutcome::err("ReadLints: not available over RemoteShell"),
        "LspDiagnostics" | "LspDefinition" | "LspReferences" | "LspHover" | "LspSymbols" => {
            ToolOutcome::err(format!("{tool_name}: not available over RemoteShell"))
        }
        "SemanticSearch" => ToolOutcome::err("SemanticSearch: not available over RemoteShell"),
        name if RESTRUCTURE_TOOL_NAMES.contains(&name) => {
            ToolOutcome::err(format!("{tool_name}: not available over RemoteShell"))
        }
        other => ToolOutcome::err(format!("unknown tool: {other}")),
    };

    if tool_name == "Shell" || tool_name == "Await" {
        return outcome;
    }

    let task_id = crate::shell_tool::register_sync_task(tasks, session_id, &kind, &outcome).await;
    ToolOutcome {
        result_json: outcome.result_json,
        is_error: outcome.is_error,
        error_message: outcome.error_message,
        job_id: task_id,
        job_running: false,
    }
}

async fn remote_tool_read(shell: &dyn Shell, args: &serde_json::Value) -> ToolOutcome {
    let path_str = match args.get("path").and_then(|v| v.as_str()) {
        Some(p) => p,
        None => return ToolOutcome::err("Read: missing 'path' argument"),
    };
    let offset = args.get("offset").and_then(|v| v.as_u64());
    let limit = args.get("limit").and_then(|v| v.as_u64());
    match shell.read_to_string(path_str).await {
        Ok(content) => {
            ToolOutcome::ok(crate::read_window::line_window(&content, offset, limit).to_string())
        }
        Err(e) if e.to_string().contains("No such file") => ToolOutcome {
            result_json: serde_json::json!({ "error": "file not found" }).to_string(),
            is_error: true,
            error_message: "file not found".to_string(),
            job_id: String::new(),
            job_running: false,
        },
        Err(e) => ToolOutcome::err(format!("Read: {e}")),
    }
}

async fn remote_tool_write(shell: &dyn Shell, args: &serde_json::Value) -> ToolOutcome {
    let path_str = match args.get("path").and_then(|v| v.as_str()) {
        Some(p) => p,
        None => return ToolOutcome::err("Write: missing 'path' argument"),
    };
    let contents = match args.get("contents").and_then(|v| v.as_str()) {
        Some(c) => c,
        None => return ToolOutcome::err("Write: missing 'contents' argument"),
    };
    match shell.write_string(path_str, contents).await {
        Ok(()) => {
            let bytes = contents.len();
            ToolOutcome::ok(serde_json::json!({ "bytes_written": bytes }).to_string())
        }
        Err(e) => ToolOutcome::err(format!("Write: {e}")),
    }
}

async fn remote_tool_str_replace(shell: &dyn Shell, args: &serde_json::Value) -> ToolOutcome {
    let path_str = match args.get("path").and_then(|v| v.as_str()) {
        Some(p) => p,
        None => return ToolOutcome::err("StrReplace: missing 'path' argument"),
    };
    let old_string = match args.get("old_string").and_then(|v| v.as_str()) {
        Some(s) => s,
        None => return ToolOutcome::err("StrReplace: missing 'old_string' argument"),
    };
    let new_string = match args.get("new_string").and_then(|v| v.as_str()) {
        Some(s) => s,
        None => return ToolOutcome::err("StrReplace: missing 'new_string' argument"),
    };
    let content = match shell.read_to_string(path_str).await {
        Ok(c) => c,
        Err(e) => return ToolOutcome::err(format!("StrReplace: read failed: {e}")),
    };
    let Some(edit_offset) = content.find(old_string) else {
        return ToolOutcome::err_json(serde_json::json!({
            "error": "StrReplace: old_string not found in file",
            "matchedOccurrences": 0
        }));
    };
    let count = content.matches(old_string).count();
    if count > 1 {
        return ToolOutcome::err(format!(
            "StrReplace: old_string matches {count} times (must be unique)"
        ));
    }
    let updated = content.replacen(old_string, new_string, 1);
    let region = crate::edited_region::edited_region(&updated, edit_offset);
    match shell.write_string(path_str, &updated).await {
        Ok(()) => ToolOutcome::ok(
            serde_json::json!({
                "replaced": true,
                "matchedOccurrences": count,
                "bytes_written": updated.len(),
                "edited_region": region.text,
                "edited_line": region.line,
            })
            .to_string(),
        ),
        Err(e) => ToolOutcome::err(format!("StrReplace: write failed: {e}")),
    }
}

async fn remote_tool_delete(shell: &dyn Shell, args: &serde_json::Value) -> ToolOutcome {
    let path_str = match args.get("path").and_then(|v| v.as_str()) {
        Some(p) => p,
        None => return ToolOutcome::err("Delete: missing 'path' argument"),
    };
    let abs = match contain_remote_path(shell.root(), path_str) {
        Ok(p) => p,
        Err(e) => return ToolOutcome::err(format!("Delete: {e}")),
    };
    let cmd = format!("rm -f {}", shell_single_quote(&abs));
    match shell.run(&cmd).await {
        Ok(out) if out.status.success() => {
            ToolOutcome::ok(serde_json::json!({ "deleted": true }).to_string())
        }
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let detail = if stderr.is_empty() {
                format!("rm exited with status {}", out.status.code().unwrap_or(-1))
            } else {
                stderr
            };
            ToolOutcome::err(format!("Delete: {detail}"))
        }
        Err(e) => ToolOutcome::err(format!("Delete: {e}")),
    }
}

async fn remote_tool_grep(shell: &dyn Shell, args: &serde_json::Value) -> ToolOutcome {
    let pattern = match args.get("pattern").and_then(|v| v.as_str()) {
        Some(p) => p,
        None => return ToolOutcome::err("Grep: missing 'pattern' argument"),
    };
    let limit = args.get("limit").and_then(|v| v.as_u64());
    let quoted = shell_single_quote(pattern);
    let cmd = format!("rg --json -e {} .", quoted);
    match shell.run(&cmd).await {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let mut matches = vec![];
            for line in stdout.lines() {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                    if v.get("type").and_then(|t| t.as_str()) == Some("match") {
                        matches.push(v);
                    }
                }
            }
            ToolOutcome::ok(
                crate::search_window::result_window(matches, limit, "matches", "total_matches")
                    .to_string(),
            )
        }
        Err(e) => ToolOutcome::err(format!("Grep: rg execution failed: {e}")),
    }
}

async fn remote_tool_glob(shell: &dyn Shell, args: &serde_json::Value) -> ToolOutcome {
    let pattern = match args.get("pattern").and_then(|v| v.as_str()) {
        Some(p) => p,
        None => return ToolOutcome::err("Glob: missing 'pattern' argument"),
    };
    let limit = args.get("limit").and_then(|v| v.as_u64());
    let quoted = shell_single_quote(pattern);
    let cmd = format!(
        "find . -path ./{} -prune -o -name {} -print | sed 's|^\\./||'",
        quoted, quoted
    );
    match shell.run(&cmd).await {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let paths: Vec<serde_json::Value> = stdout
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(|l| serde_json::Value::String(l.to_string()))
                .collect();
            ToolOutcome::ok(
                crate::search_window::result_window(paths, limit, "paths", "total_paths")
                    .to_string(),
            )
        }
        Err(e) => ToolOutcome::err(format!("Glob: {e}")),
    }
}

async fn remote_tool_shell(
    shell: &dyn Shell,
    args: &serde_json::Value,
    tasks: &dyn Tasks,
    session_id: &str,
    kind: &str,
) -> ToolOutcome {
    let command = match args.get("command").and_then(|v| v.as_str()) {
        Some(c) => c.to_string(),
        None => return ToolOutcome::err("Shell: missing 'command' argument"),
    };
    let block_until_ms = args
        .get("block_until_ms")
        .and_then(|v| v.as_i64())
        .unwrap_or(30_000);
    if block_until_ms == 0 {
        return ToolOutcome::err("Shell: background jobs are not supported over RemoteShell");
    }
    let timeout = std::time::Duration::from_millis(block_until_ms as u64);
    let fut = shell.run(&command);
    match tokio::time::timeout(timeout, fut).await {
        Ok(Ok(out)) => {
            let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
            let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
            let exit_code = out.status.code().unwrap_or(-1);
            let outcome = ToolOutcome::ok(
                serde_json::json!({
                    "stdout": stdout,
                    "stderr": stderr,
                    "exit_code": exit_code,
                })
                .to_string(),
            );
            let task_id =
                crate::shell_tool::register_sync_task(tasks, session_id, kind, &outcome).await;
            ToolOutcome {
                job_id: task_id,
                ..outcome
            }
        }
        Ok(Err(e)) => ToolOutcome::err(format!("Shell: {e}")),
        Err(_) => ToolOutcome::err(format!("Shell: timed out after {}ms", block_until_ms)),
    }
}
