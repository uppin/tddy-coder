//! One double for the ports a session host runs and lists exec tools and records starts with.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use futures_util::StreamExt;
use tddy_remote_shell_api::api::{ExecRequest, RemoteShell};
use tddy_service_interface::proto::session::start_session_event::Event;
use tddy_tool_engine_api::api::exec_tools::{ExecToolCall, ExecTools};
use tddy_tool_engine_api::api::lsp_roots::LspRootPort;
use tddy_tool_engine_api::api::offered_tools::{
    OfferedTools, OfferedToolsQuery, OfferedToolsUnknown,
};
use tddy_tool_engine_api::api::project_home_tools::{
    HomeToolCall, LspRootToolCall, ProjectHomeHost, ProjectHomeTools,
};
use tddy_tool_engine_api::api::reach::{ReachRoots, SessionReach, SessionReaches};
use tddy_tool_engine_api::api::session_tool_role::SessionToolRole;
use tddy_tool_engine_api::api::session_tools::SessionTools;
use tddy_tool_engine_api::api::shell_exec_tools::{ShellExecToolCall, ShellExecTools};
use tddy_tool_engine_api::api::start_ledger::{
    SessionStartLedger, StartEvents, StartHandle, StartLedgerRecord, StartLedgers, StartState,
    StartedSessionDetails,
};
use tddy_tool_engine_api::api::typing::{TerminalTyping, TypingTerminal};
use tddy_tool_engine_contract::{ToolDef, ToolOutcome};
use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;

/// What one listing was asked with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Asked {
    pub(crate) role: SessionToolRole,
    pub(crate) sessions_base: Option<PathBuf>,
    pub(crate) session_id: String,
}

/// `local` reads and writes files through the call's `fs`; `over_shell` sends
/// `"<root> <tool> <args>"` to the shell and answers its output or its error; `offered` records the
/// query and answers [`RecordedTools::OFFERED`] alone, which is also a main's one pre-approved
/// tool; `starts` keeps each start in memory; `project_home`, `reaches` and `typing` refuse
/// everything. Clones share what was recorded.
#[derive(Clone, Default)]
pub(crate) struct RecordedTools {
    asked: Arc<Mutex<Vec<Asked>>>,
    local_roots: Arc<Mutex<Vec<PathBuf>>>,
    starts: Arc<Mutex<HashMap<String, StartLedgerRecord>>>,
}

impl RecordedTools {
    pub(crate) const OFFERED: &'static str = "ARecordedTool";

    /// The ports, all this double.
    pub(crate) fn as_session_tools(&self) -> SessionTools {
        SessionTools {
            local: Arc::new(self.clone()),
            over_shell: Arc::new(self.clone()),
            offered: Arc::new(self.clone()),
            starts: Arc::new(self.clone()),
            project_home: Arc::new(self.clone()),
            reaches: Arc::new(self.clone()),
            typing: Arc::new(self.clone()),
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

impl StartLedgers for RecordedTools {
    fn recovered_in_session_dir(
        &self,
        _session_dir: &Path,
        _fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> anyhow::Result<Arc<dyn SessionStartLedger>> {
        Ok(Arc::new(self.clone()))
    }
}

#[async_trait]
impl SessionStartLedger for RecordedTools {
    fn read(&self, start_id: &str) -> anyhow::Result<StartLedgerRecord> {
        self.starts
            .lock()
            .expect("the starts")
            .get(start_id)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("no start {start_id} is recorded for this session"))
    }

    async fn begin(
        &self,
        mut events: StartEvents,
        _details: Option<Arc<dyn StartedSessionDetails>>,
    ) -> Result<StartHandle, String> {
        let started = match events.next().await {
            Some(Ok(event)) => match event.event {
                Some(Event::Started(started)) => started,
                _ => return Err("the start did not name its task".to_string()),
            },
            Some(Err(status)) => return Err(status.message().to_string()),
            None => return Err("the start ended before naming its task".to_string()),
        };
        let mut starts = self.starts.lock().expect("the starts");
        let start_id = format!("start-{}", starts.len() + 1);
        let handle = StartHandle {
            start_id: start_id.clone(),
            task_id: started.task_id,
            daemon_instance_id: started.daemon_instance_id,
        };
        starts.insert(start_id.clone(), a_running_record(&handle));
        drop(starts);
        tokio::spawn(record_how_it_ends(
            Arc::clone(&self.starts),
            start_id,
            events,
        ));
        Ok(handle)
    }
}

fn a_running_record(handle: &StartHandle) -> StartLedgerRecord {
    StartLedgerRecord {
        start_id: handle.start_id.clone(),
        task_id: handle.task_id.clone(),
        daemon_instance_id: handle.daemon_instance_id.clone(),
        state: StartState::Running,
        step: None,
        clone_progress: None,
        session_id: None,
        branch: None,
        worktree: None,
        error: None,
        updated_at_unix_ms: 0,
        display_name: None,
        remote_calls: Vec::new(),
        in_flight_remote_calls: Vec::new(),
        base_commit: None,
        base_behind: None,
    }
}

/// Drain `events` up to the start's result or failure, and record which it was.
async fn record_how_it_ends(
    starts: Arc<Mutex<HashMap<String, StartLedgerRecord>>>,
    start_id: String,
    mut events: StartEvents,
) {
    let mut ending = (StartState::Failed, None);
    while let Some(event) = events.next().await {
        match event {
            Ok(event) => {
                if let Some(Event::Result(response)) = event.event {
                    ending = (StartState::Succeeded, Some(response.session_id));
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let mut starts = starts.lock().expect("the starts");
    let record = starts.get_mut(&start_id).expect("the start was recorded");
    (record.state, record.session_id) = ending;
}

const NOT_DOUBLED: &str = "the double runs no main's tool, builds no reach and types nothing";

#[async_trait]
impl ProjectHomeTools for RecordedTools {
    async fn execute(&self, _host: &dyn ProjectHomeHost, _call: HomeToolCall<'_>) -> ToolOutcome {
        failed(NOT_DOUBLED.to_string())
    }

    async fn execute_lsp_root(
        &self,
        _roots: &dyn LspRootPort,
        _call: LspRootToolCall<'_>,
    ) -> ToolOutcome {
        failed(NOT_DOUBLED.to_string())
    }
}

impl SessionReaches for RecordedTools {
    fn over(&self, _roots: ReachRoots) -> Arc<dyn SessionReach> {
        Arc::new(self.clone())
    }
}

#[async_trait]
impl SessionReach for RecordedTools {
    fn roots(&self) -> &[PathBuf] {
        &[]
    }

    fn resolve(&self, _arg_path: &str) -> Result<PathBuf, String> {
        Err(NOT_DOUBLED.to_string())
    }

    fn check_listed(&self, _files: Option<&dyn WorktreeFiles>, _path: &Path) -> Result<(), String> {
        Err(NOT_DOUBLED.to_string())
    }

    fn lsp_root_for(
        &self,
        _fs: &dyn tddy_fs_contract::Fs,
        _args: &serde_json::Value,
        _added_roots: &[PathBuf],
    ) -> Result<PathBuf, String> {
        Err(NOT_DOUBLED.to_string())
    }

    async fn execute(
        &self,
        _fs: &dyn tddy_fs_contract::Fs,
        _files: Option<&dyn WorktreeFiles>,
        _tool_name: &str,
        _args_json: &str,
    ) -> ToolOutcome {
        failed(NOT_DOUBLED.to_string())
    }
}

#[async_trait]
impl TerminalTyping for RecordedTools {
    async fn paste_and_submit(
        &self,
        _terminal: &dyn TypingTerminal,
        _text: &str,
        _submit_key: &str,
        _bracketed_paste: bool,
    ) -> Result<Option<bool>, String> {
        Err(NOT_DOUBLED.to_string())
    }
}

impl OfferedTools for RecordedTools {
    fn project_home_allowed_tools(&self) -> Vec<String> {
        vec![Self::OFFERED.to_string()]
    }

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
