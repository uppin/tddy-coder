//! The profile store (`#remote-deploy` 2/8): one YAML file per profile under
//! `<tddy data dir>/deploy-profiles/`, read on every call and validated on every write.
//!
//! A write is refused, naming the field, when: the id is not `[a-z0-9-]{1,64}`; `input_schema` or
//! `output_schema` does not compile as a JSON Schema; a `{{input.<name>}}` placeholder in `command`
//! names no property of `input_schema`; [`TRANSFER_KEYWORD`] sits on an input that is not a string
//! or holds anything but `file` / `directory`; [`ROUTE_KEYWORD`] sits on an input that is not an
//! integer. Files are written atomically.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use tddy_fs_contract::Fs;

use crate::api::{
    DeployProfile, ProfileEntry, ProfileError, ProfileStore, ROUTE_KEYWORD, TRANSFER_KEYWORD,
};

/// The profiles under one directory.
pub struct FileProfileStore {
    fs: Arc<dyn Fs>,
    dir: PathBuf,
}

impl FileProfileStore {
    /// The profiles in `dir` (created on the first write), reached through `fs`.
    pub fn new(fs: Arc<dyn Fs>, dir: PathBuf) -> Self {
        Self { fs, dir }
    }
}

/// Check `profile` against every rule a write enforces.
pub fn validate(profile: &DeployProfile) -> Result<(), ProfileError> {
    // TODO(profile-store): implement — id, schemas, placeholders, keyword placement.
    let _ = (profile, TRANSFER_KEYWORD, ROUTE_KEYWORD);
    todo!("profile-store: validate")
}

impl ProfileStore for FileProfileStore {
    fn list(&self) -> io::Result<Vec<ProfileEntry>> {
        // TODO(profile-store): implement — every `*.yaml`, parsed and validated, ordered by id.
        let _ = (&self.fs, &self.dir);
        todo!("profile-store: list")
    }

    fn get(&self, id: &str) -> Result<DeployProfile, ProfileError> {
        // TODO(profile-store): implement — `<id>.yaml`, parsed and validated.
        let _ = id;
        todo!("profile-store: get")
    }

    fn put(&self, profile: DeployProfile) -> Result<(), ProfileError> {
        // TODO(profile-store): implement — validate, then write `<id>.yaml` atomically.
        let _ = profile;
        todo!("profile-store: put")
    }

    fn delete(&self, id: &str) -> Result<bool, ProfileError> {
        // TODO(profile-store): implement — remove `<id>.yaml`.
        let _ = id;
        todo!("profile-store: delete")
    }
}
