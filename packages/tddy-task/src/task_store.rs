//! Where kept tasks live on disk: `<root>/<task_id>/task.json` (kind, session, labels, created,
//! status, finished) and `<root>/<task_id>/log.jsonl` (the line log), through the `tddy-fs` port.
//!
//! A kept task is restored by the next registry on the same root as a finished task; one that was
//! still running when its registry stopped reads `Failed { DAEMON_RESTARTED }`. Entries older than
//! [`KEPT_TASK_TTL`] are dropped at restore.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tddy_task_handle::json_wire::{self, Json};
use tddy_task_handle::task_log::TaskLogError;
use tddy_task_handle::{TaskId, TaskLabels, TaskStatus};

/// How long a kept task is kept after it finished.
pub const KEPT_TASK_TTL: Duration = Duration::from_secs(24 * 60 * 60);

/// The failure message of a task that was running when its registry stopped.
pub const DAEMON_RESTARTED: &str = "daemon restarted";

/// The on-disk home of kept tasks.
#[derive(Debug, Clone)]
pub struct TaskStore {
    fs: Arc<dyn tddy_fs_contract::Fs>,
    root: PathBuf,
}

/// What is known about one kept task, as written to (and read back from) its `task.json`.
#[derive(Debug, Clone)]
pub(crate) struct KeptTaskRecord {
    pub task_id: TaskId,
    pub kind: String,
    pub session_id: String,
    pub labels: TaskLabels,
    pub created_unix_ms: u64,
    pub status: TaskStatus,
    pub finished_unix_ms: Option<u64>,
}

impl TaskStore {
    pub fn new(fs: Arc<dyn tddy_fs_contract::Fs>, root: PathBuf) -> Self {
        Self { fs, root }
    }

    /// The file-system port the store writes through.
    pub fn fs(&self) -> Arc<dyn tddy_fs_contract::Fs> {
        Arc::clone(&self.fs)
    }

    /// Where `task_id`'s line log is mirrored.
    pub(crate) fn log_path(&self, task_id: &TaskId) -> PathBuf {
        self.root.join(task_id.0.clone()).join("log.jsonl")
    }

    /// Write (or rewrite) one kept task's `task.json`. The registry writes it when the task is
    /// spawned — a task still running at a restart must be in the store to be restored failed —
    /// and rewrites it just before the terminal status is published, so a reader that observes the
    /// terminal status cannot fail to see the record.
    pub(crate) fn save_task(&self, record: &KeptTaskRecord) -> Result<(), TaskLogError> {
        let path = self.task_json_path(&record.task_id);
        self.fs
            .write_atomic(&path, encode_task_record(record).as_bytes(), None)
            .map_err(|error| TaskLogError::Io(format!("{}: {error}", path.display())))
    }

    /// Every kept task's record, one directory per task.
    pub(crate) fn list_tasks(&self) -> Result<Vec<KeptTaskRecord>, TaskLogError> {
        if !self.fs.exists(&self.root) {
            return Ok(Vec::new());
        }
        let mut records = Vec::new();
        for entry in self
            .fs
            .read_dir(&self.root)
            .map_err(|error| TaskLogError::Io(format!("{}: {error}", self.root.display())))?
        {
            let path = entry.join("task.json");
            let contents = self
                .fs
                .read_to_string(&path)
                .map_err(|error| TaskLogError::Io(format!("{}: {error}", path.display())))?;
            records.push(
                decode_task_record(&contents)
                    .map_err(|error| TaskLogError::Io(format!("{}: {error}", path.display())))?,
            );
        }
        Ok(records)
    }

    /// Drop one kept task's directory: its entry outlived [`KEPT_TASK_TTL`].
    pub(crate) fn drop_task(&self, task_id: &TaskId) -> Result<(), TaskLogError> {
        let dir = self.root.join(task_id.0.clone());
        self.fs
            .remove_dir_all(&dir)
            .map_err(|error| TaskLogError::Io(format!("{}: {error}", dir.display())))
    }

    fn task_json_path(&self, task_id: &TaskId) -> PathBuf {
        self.root.join(task_id.0.clone()).join("task.json")
    }
}

/// A kept task's record as it stands while `status` is (about to become) its status.
pub(crate) fn kept_task_record(
    handle: &tddy_task_handle::TaskHandle,
    status: &TaskStatus,
) -> KeptTaskRecord {
    KeptTaskRecord {
        task_id: handle.id.clone(),
        kind: handle.kind.clone(),
        session_id: handle.session_id.clone(),
        labels: handle.labels().clone(),
        created_unix_ms: handle.created_unix_ms,
        status: status.clone(),
        finished_unix_ms: status
            .is_terminal()
            .then(tddy_task_handle::task_log::now_unix_ms),
    }
}

fn status_name(status: &TaskStatus) -> &'static str {
    match status {
        TaskStatus::Pending => "pending",
        TaskStatus::Running => "running",
        TaskStatus::Completed { .. } => "completed",
        TaskStatus::Failed { .. } => "failed",
        TaskStatus::Cancelled => "cancelled",
    }
}

fn encode_task_record(record: &KeptTaskRecord) -> String {
    let mut fields = vec![
        format!("\"task_id\":{}", json_wire::quoted(&record.task_id.0)),
        format!("\"kind\":{}", json_wire::quoted(&record.kind)),
        format!("\"session_id\":{}", json_wire::quoted(&record.session_id)),
        format!(
            "\"labels\":{}",
            json_wire::object_from_map(&record.labels.0)
        ),
        format!("\"created_unix_ms\":{}", record.created_unix_ms),
        format!(
            "\"status\":{}",
            json_wire::quoted(status_name(&record.status))
        ),
    ];
    if let TaskStatus::Completed {
        exit_code: Some(exit_code),
    } = &record.status
    {
        fields.push(format!("\"exit_code\":{exit_code}"));
    }
    if let TaskStatus::Failed { message } = &record.status {
        fields.push(format!("\"message\":{}", json_wire::quoted(message)));
    }
    if let Some(finished) = record.finished_unix_ms {
        fields.push(format!("\"finished_unix_ms\":{finished}"));
    }
    format!("{{{}}}", fields.join(","))
}

/// The stored status: its name plus the optional fields a terminal status carries.
fn decode_status(value: &Json) -> Result<TaskStatus, String> {
    let name = value
        .get("status")
        .and_then(Json::as_str)
        .ok_or("missing status")?;
    match name {
        "completed" => Ok(TaskStatus::Completed {
            exit_code: value
                .get("exit_code")
                .and_then(Json::as_i64)
                .map(|code| code as i32),
        }),
        "failed" => Ok(TaskStatus::Failed {
            message: value
                .get("message")
                .and_then(Json::as_str)
                .unwrap_or_default()
                .to_string(),
        }),
        "cancelled" => Ok(TaskStatus::Cancelled),
        "pending" => Ok(TaskStatus::Pending),
        "running" => Ok(TaskStatus::Running),
        other => Err(format!("unknown status {other:?}")),
    }
}

fn decode_task_record(text: &str) -> Result<KeptTaskRecord, String> {
    let value = json_wire::parse(text)?;
    let task_id = value
        .get("task_id")
        .and_then(Json::as_str)
        .ok_or("missing task_id")?
        .to_string();
    let kind = value
        .get("kind")
        .and_then(Json::as_str)
        .ok_or("missing kind")?
        .to_string();
    let session_id = value
        .get("session_id")
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_string();
    let mut labels = TaskLabels::default();
    if let Some(Json::Obj(fields)) = value.get("labels") {
        for (key, entry) in fields {
            if let Json::Str(text) = entry {
                labels.0.insert(key.clone(), text.clone());
            }
        }
    }
    let created_unix_ms = value
        .get("created_unix_ms")
        .and_then(Json::as_i64)
        .ok_or("missing created_unix_ms")?;
    let status = decode_status(&value)?;
    let finished_unix_ms = value
        .get("finished_unix_ms")
        .and_then(Json::as_i64)
        .map(|ms| ms as u64);
    Ok(KeptTaskRecord {
        task_id: TaskId(task_id),
        kind,
        session_id,
        labels,
        created_unix_ms: created_unix_ms.max(0) as u64,
        status,
        finished_unix_ms,
    })
}
