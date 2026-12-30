//! This crate behind the ports of its api.

use std::path::Path;

use tddy_fs_contract::Fs;
use tddy_git_exec_contract::GitProgram;
use tddy_service_interface::proto::activity::{AgentActivityDeltaChunk, AgentActivityRecord};
use tddy_session_sync_api::api::delta::{ApplyOutcome, Delta, DeltaError};
use tddy_session_sync_api::api::marker::{MirrorError, MirrorMarker};
use tddy_session_sync_api::api::mirrors::{SessionMirror, SessionMirrors};
use tddy_session_sync_api::api::record::RecordDecision;

use crate::mirror::Mirror;
use crate::sync::delta::{decide_record, reassemble};

/// The [`SessionMirrors`] that keeps a mirror with git.
pub struct GitSessionMirrors;

impl SessionMirrors for GitSessionMirrors {
    fn open_or_create(
        &self,
        fs: &dyn Fs,
        git: GitProgram,
        dest: &Path,
        marker: MirrorMarker,
    ) -> Result<Box<dyn SessionMirror>, MirrorError> {
        let mirror = Mirror::open_or_create(fs, git, dest, marker)?;
        Ok(Box::new(mirror))
    }
}

impl SessionMirror for Mirror {
    fn marker(&self) -> &MirrorMarker {
        Mirror::marker(self)
    }

    fn decide(&self, record: &AgentActivityRecord) -> RecordDecision {
        decide_record(record, Mirror::marker(self).last_seq)
    }

    fn reassemble(&self, chunks: &[AgentActivityDeltaChunk]) -> Result<Delta, DeltaError> {
        reassemble(chunks)
    }

    fn apply(&mut self, fs: &dyn Fs, delta: &Delta) -> Result<ApplyOutcome, MirrorError> {
        Mirror::apply(self, fs, delta)
    }

    fn record_restored(&mut self, fs: &dyn Fs, applied_seq: u64) -> Result<(), MirrorError> {
        Mirror::record_restored(self, fs, applied_seq)
    }
}
