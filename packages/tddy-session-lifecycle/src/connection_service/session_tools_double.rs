//! One double for the three ports a session host runs and lists exec tools with.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tddy_remote_shell_api::api::{ExecRequest, RemoteShell};
use tddy_tool_engine_api::api::catalog::ToolDef;
use tddy_tool_engine_api::api::exec_tools::{ExecToolCall, ExecTools};
use tddy_tool_engine_api::api::offered_tools::{
    OfferedTools, OfferedToolsQuery, OfferedToolsUnknown,
};
use tddy_tool_engine_api::api::outcome::ToolOutcome;
use tddy_tool_engine_api::api::session_tool_role::SessionToolRole;
use tddy_tool_engine_api::api::session_tools::SessionTools;
use tddy_tool_engine_api::api::shell_exec_tools::{ShellExecToolCall, ShellExecTools};

/// What one listing was asked with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Asked {
    pub(crate) role: SessionToolRole,
    pub(crate) sessions_base: Option<PathBuf>,
    pub(crate) session_id: String,
}

/// `local` reads and writes files through the call's `fs`; `over_shell` sends
/// `"<root> <tool> <args>"` to the shell and answers its output or its error; `offered` records the
/// query and answers [`RecordedTools::OFFERED`] alone. Clones share what was recorded.
#[derive(Clone, Default)]
pub(crate) struct RecordedTools {
    asked: Arc<Mutex<Vec<Asked>>>,
    local_roots: Arc<Mutex<Vec<PathBuf>>>,
}

impl RecordedTools {
    pub(crate) const OFFERED: &'static str = "ARecordedTool";

    /// The three ports, all this double.
    pub(crate) fn as_session_tools(&self) -> SessionTools {
        SessionTools {
            local: Arc::new(self.clone()),
            over_shell: Arc::new(self.clone()),
            offered: Arc::new(self.clone()),
        }
    }

    pub(crate) fn asked(&self) -> Vec<Asked> {
        self.asked.lock().expect("the listings asked").clone()
    }

    /// The root of every call run on this host's own files.
    pub(crate) fn local_roots(&self) -> Vec<PathBuf> {
        self.local_roots.lock().expect("the local roots").clone()
    }
}

fn failed(message: String) -> ToolOutcome {
    ToolOutcome {
        result_json: String::new(),
        is_error: true,
        error_message: message,
        job_id: String::new(),
        job_running: false,
    }
}

fn done(result_json: String) -> ToolOutcome {
    ToolOutcome {
        result_json,
        is_error: false,
        error_message: String::new(),
        job_id: String::new(),
        job_running: false,
    }
}

#[async_trait]
impl ExecTools for RecordedTools {
    async fn execute(&self, call: ExecToolCall<'_>) -> ToolOutcome {
        self.local_roots
            .lock()
            .expect("the local roots")
            .push(call.worktree_root.to_path_buf());
        let args: serde_json::Value = match serde_json::from_str(call.args_json) {
            Ok(args) => args,
            Err(e) => return failed(e.to_string()),
        };
        let path = call
            .worktree_root
            .join(args["path"].as_str().unwrap_or_default());
        match call.tool_name {
            "Read" => match call.fs.read_to_string(&path) {
                Ok(content) => done(serde_json::json!({ "content": content }).to_string()),
                Err(e) => failed(e.to_string()),
            },
            "Write" => {
                let contents = args["contents"].as_str().unwrap_or_default();
                let written = call
                    .fs
                    .create_dir_all(path.parent().unwrap_or(Path::new("")))
                    .and_then(|()| call.fs.write(&path, contents.as_bytes()));
                match written {
                    Ok(()) => {
                        done(serde_json::json!({ "bytes_written": contents.len() }).to_string())
                    }
                    Err(e) => failed(e.to_string()),
                }
            }
            other => failed(format!("the double does not run {other}")),
        }
    }
}

#[async_trait]
impl ShellExecTools for RecordedTools {
    async fn execute_over(
        &self,
        shell: Arc<dyn RemoteShell>,
        call: ShellExecToolCall<'_>,
    ) -> ToolOutcome {
        let command = format!("{} {} {}", call.root, call.tool_name, call.args_json);
        match shell.exec(ExecRequest::new(command)).await {
            Ok(output) => done(String::from_utf8_lossy(&output.stdout).into_owned()),
            Err(e) => failed(e.to_string()),
        }
    }
}

impl OfferedTools for RecordedTools {
    fn offered_to(
        &self,
        query: OfferedToolsQuery<'_>,
    ) -> Result<Vec<ToolDef>, OfferedToolsUnknown> {
        self.asked.lock().expect("the listings asked").push(Asked {
            role: query.role,
            sessions_base: query.sessions_base.map(Path::to_path_buf),
            session_id: query.session_id.to_string(),
        });
        Ok(vec![ToolDef {
            name: Self::OFFERED.to_string(),
            description: String::new(),
            input_schema_json: "{}".to_string(),
        }])
    }
}
