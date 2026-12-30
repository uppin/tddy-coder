//! The ports a daemon holds a hosted clone's mirror through. The git work is the implementation's;
//! the wiring installs a [`SessionMirrors`].

use std::path::Path;

use tddy_fs_contract::Fs;
use tddy_git_exec_contract::GitProgram;
use tddy_service_interface::proto::activity::{AgentActivityDeltaChunk, AgentActivityRecord};

use crate::api::delta::{ApplyOutcome, Delta, DeltaError};
use crate::api::marker::{MirrorError, MirrorMarker};
use crate::api::record::RecordDecision;

/// A checkout this daemon keeps equal to a session's.
pub trait SessionMirror: Send + Sync {
    /// The marker as it currently stands.
    fn marker(&self) -> &MirrorMarker;
    /// What to do about `record`, given the last sequence applied here.
    fn decide(&self, record: &AgentActivityRecord) -> RecordDecision;
    /// The delta its stream's `chunks` carry.
    fn reassemble(&self, chunks: &[AgentActivityDeltaChunk]) -> Result<Delta, DeltaError>;
    /// Apply one delta, or say why it cannot be applied.
    fn apply(&mut self, fs: &dyn Fs, delta: &Delta) -> Result<ApplyOutcome, MirrorError>;
    /// Record that the mirror was restored from git rather than advanced by a patch.
    fn record_restored(&mut self, fs: &dyn Fs, applied_seq: u64) -> Result<(), MirrorError>;
}

/// Opens the mirror at a directory, or claims the directory as one.
pub trait SessionMirrors: Send + Sync {
    fn open_or_create(
        &self,
        fs: &dyn Fs,
        git: GitProgram,
        dest: &Path,
        marker: MirrorMarker,
    ) -> Result<Box<dyn SessionMirror>, MirrorError>;
}
