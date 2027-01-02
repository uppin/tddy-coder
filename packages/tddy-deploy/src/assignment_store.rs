//! The session assignment store (`#remote-deploy` 4/8): one YAML file per session under
//! `<tddy data dir>/deploy-assignments/<session_id>.yaml`, holding the profiles that session may
//! use. Files are written atomically; a session with no assignments has no file.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use tddy_fs_contract::Fs;

use crate::api::{AssignmentStore, SessionProfileRef};

/// The assignments under one directory.
pub struct FileAssignmentStore {
    fs: Arc<dyn Fs>,
    dir: PathBuf,
}

impl FileAssignmentStore {
    /// The assignments in `dir` (created on the first write), reached through `fs`.
    pub fn new(fs: Arc<dyn Fs>, dir: PathBuf) -> Self {
        Self { fs, dir }
    }
}

impl AssignmentStore for FileAssignmentStore {
    fn assignments(&self, session_id: &str) -> io::Result<Vec<SessionProfileRef>> {
        // TODO(session-assignment): implement — read <dir>/<session_id>.yaml; none → empty.
        let _ = (&self.fs, &self.dir, session_id);
        todo!("session-assignment: assignments")
    }

    fn set(&self, session_id: &str, refs: Vec<SessionProfileRef>) -> io::Result<()> {
        // TODO(session-assignment): implement — validate the id, write atomically, empty → remove.
        let _ = (&self.fs, &self.dir, session_id, refs);
        todo!("session-assignment: set")
    }
}
