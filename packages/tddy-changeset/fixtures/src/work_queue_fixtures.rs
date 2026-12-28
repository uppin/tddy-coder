//! Test fixtures for code that reads or writes a session's PR stack.
//!
//! A work queue lives in its owning session's directory, so a test needs the layout the daemon lays
//! out — a session directory at `<base>/sessions/<id>` with a `.session.yaml` naming its project —
//! not a bare temp directory. The layout is written through the filesystem port the test names,
//! over the record values of `tddy-changeset-format`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use tddy_changeset_format::session_metadata::{
    InitialToolSessionMetadataOpts, SessionMetadata, SESSION_METADATA_FILENAME,
};
use tddy_changeset_format::session_work_queue::SessionWorkQueues;
use tddy_changeset_format::work_queue_store::WorkQueueStore;
use tddy_changeset_format::{changeset, session_lifecycle};
use tddy_fs_contract::Fs;

/// The project every fixture session belongs to.
pub const A_PROJECT: &str = "proj-test";

/// One host's data directory: `sessions/` beside `projects/`, removed with the world.
pub struct AStackHost {
    root: tempfile::TempDir,
    fs: Arc<dyn Fs>,
}
/// An empty host, its records written through `fs` (the disk, for every reader of them).
pub fn a_stack_host(fs: Arc<dyn Fs>) -> AStackHost {
    AStackHost {
        root: tempfile::tempdir().expect("temp host data dir"),
        fs,
    }
}

impl AStackHost {
    /// The filesystem port the host's records are written through.
    pub fn fs(&self) -> Arc<dyn Fs> {
        Arc::clone(&self.fs)
    }

    /// The host's data directory, the `sessions_base` every sessions-layout reader takes.
    pub fn base(&self) -> &Path {
        self.root.path()
    }

    /// `<base>/projects`.
    pub fn projects_dir(&self) -> PathBuf {
        self.root.path().join("projects")
    }

    /// The host's stack store.
    pub fn store(&self) -> WorkQueueStore {
        WorkQueueStore::with_fs(self.base(), Arc::clone(&self.fs))
    }

    /// The directory of session `session_id`, with `.session.yaml` naming [`A_PROJECT`] and
    /// `changeset` as its manifest. The session owns no queue; use [`Self::orchestrator`] for one
    /// that does.
    pub fn session(&self, session_id: &str, changeset: changeset::model::Changeset) -> PathBuf {
        self.session_of_project(session_id, A_PROJECT, changeset)
    }

    /// [`Self::session`] in project `project_id`.
    pub fn session_of_project(
        &self,
        session_id: &str,
        project_id: &str,
        changeset: changeset::model::Changeset,
    ) -> PathBuf {
        let dir = session_lifecycle::unified_session_dir_path(self.base(), session_id);
        self.fs.create_dir_all(&dir).expect("session dir");
        write_initial_session_metadata(&*self.fs, &dir, project_id);
        write_changeset_yaml(&*self.fs, &dir, &changeset);
        dir
    }

    /// A session that owns `stack` as its work queue.
    pub fn orchestrator(
        &self,
        session_id: &str,
        stack: changeset::work_queue::WorkQueue,
    ) -> PathBuf {
        let dir = self.session(
            session_id,
            changeset::model::Changeset {
                recipe: Some("pr-stack".to_string()),
                ..changeset::model::Changeset::default()
            },
        );
        seed_session_stack(Arc::clone(&self.fs), &dir, stack);
        dir
    }
}

/// Write `.session.yaml` naming `project_id` for the fresh session directory at `dir` — the
/// record a session start writes, through the port's atomic write.
fn write_initial_session_metadata(fs: &dyn Fs, dir: &Path, project_id: &str) {
    let session_id = dir
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .expect("session dir has a basename")
        .to_string();
    let metadata = SessionMetadata::initial_tool(
        session_id,
        InitialToolSessionMetadataOpts {
            project_id: project_id.to_string(),
            ..InitialToolSessionMetadataOpts::default()
        },
    );
    let contents = serde_yaml::to_string(&metadata).expect("serialize .session.yaml");
    fs.write_atomic(
        &dir.join(SESSION_METADATA_FILENAME),
        contents.as_bytes(),
        None,
    )
    .expect("write .session.yaml");
}

/// Write `changeset` as the `changeset.yaml` of the session directory at `dir`, through the
/// port's atomic write — the same serialization and the same write the store's own writer does.
fn write_changeset_yaml(fs: &dyn Fs, dir: &Path, cs: &changeset::model::Changeset) {
    let contents = serde_yaml::to_string(cs).expect("serialize changeset.yaml");
    fs.write_atomic(&dir.join("changeset.yaml"), contents.as_bytes(), None)
        .expect("write changeset.yaml");
}

/// Make `stack` the work queue of the session at `session_dir`, giving the session a queue first
/// when it owns none (as its start would have).
pub fn seed_session_stack(
    fs: Arc<dyn Fs>,
    session_dir: &Path,
    stack: changeset::work_queue::WorkQueue,
) {
    let sessions_dir = session_dir.parent().expect("a session directory");
    let session_id = session_dir
        .file_name()
        .expect("a session directory")
        .to_string_lossy()
        .into_owned();
    let queues = SessionWorkQueues::with_fs(sessions_dir, Arc::clone(&fs));
    if queues.read(&session_id).expect("read the queue").is_none() {
        queues
            .create_for_session(&session_id, A_PROJECT, 0)
            .expect("create the session's queue");
    }
    queues
        .update(&session_id, |s| *s = stack)
        .expect("seed the session's stack");
}

/// The work queue of the session at `session_dir`.
pub fn stack_on_disk(fs: Arc<dyn Fs>, session_dir: &Path) -> changeset::work_queue::WorkQueue {
    let queues = SessionWorkQueues::with_fs(session_dir.parent().expect("a session directory"), fs);
    queues
        .read(
            session_dir
                .file_name()
                .expect("a session directory")
                .to_string_lossy()
                .as_ref(),
        )
        .expect("read the session's stack")
        .expect("the session names a stack")
        .queue
}

/// The id of the queue the session at `session_dir` owns — its own session id — or `None` when it
/// owns none.
pub fn queue_id_of(fs: Arc<dyn Fs>, session_dir: &Path) -> Option<String> {
    let queues = SessionWorkQueues::with_fs(session_dir.parent().expect("a session directory"), fs);
    queues
        .read(
            session_dir
                .file_name()
                .expect("a session directory")
                .to_string_lossy()
                .as_ref(),
        )
        .expect("read the session's queue")
        .map(|_| {
            session_dir
                .file_name()
                .expect("a session directory")
                .to_string_lossy()
                .into_owned()
        })
}

/// A host with one session directory in it (`orch`, of [`A_PROJECT`], no changeset yet) — the
/// drop-in for the bare `tempfile::TempDir` a test used before stacks lived in the project:
/// `.path()` is the session directory, and [`Self::host`] reaches the rest of the layout.
pub struct ASessionDir {
    host: AStackHost,
    dir: PathBuf,
}

/// A host holding one empty session directory.
pub fn a_stack_session_dir(fs: Arc<dyn Fs>) -> ASessionDir {
    let host = a_stack_host(Arc::clone(&fs));
    let dir = session_lifecycle::unified_session_dir_path(host.base(), "orch");
    fs.create_dir_all(&dir).expect("session dir");
    write_initial_session_metadata(&*fs, &dir, A_PROJECT);
    ASessionDir { host, dir }
}

impl ASessionDir {
    /// The session directory.
    pub fn path(&self) -> &Path {
        &self.dir
    }

    /// The host the session directory sits in.
    pub fn host(&self) -> &AStackHost {
        &self.host
    }
}

/// Write `changeset` as the manifest of the session at `session_dir` — creating the directory and
/// a `.session.yaml` naming [`A_PROJECT`] when it has none — and, when `stack` is given, make the
/// session the owner of a work queue holding it.
pub fn write_changeset_with_stack(
    fs: Arc<dyn Fs>,
    session_dir: &Path,
    changeset: changeset::model::Changeset,
    stack: Option<changeset::work_queue::WorkQueue>,
) {
    fs.create_dir_all(session_dir).expect("session dir");
    if !session_dir.join(SESSION_METADATA_FILENAME).exists() {
        write_initial_session_metadata(&*fs, session_dir, A_PROJECT);
    }
    write_changeset_yaml(&*fs, session_dir, &changeset);
    if let Some(stack) = stack {
        seed_session_stack(fs, session_dir, stack);
    }
}
