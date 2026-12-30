//! File-based session storage: the [`SessionStorage`] port over JSON snapshots on disk.

use std::path::PathBuf;
use tddy_graph::session::{Session, SessionStorage};

/// File-based session storage (JSON on disk).
pub struct FileSessionStorage {
    base_dir: PathBuf,
    fs: tddy_fs_contract::AsyncFs,
}

impl FileSessionStorage {
    /// Sessions stored as JSON files under `base_dir`, through the filesystem port `fs`.
    pub fn with_fs(base_dir: PathBuf, fs: std::sync::Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self {
            base_dir,
            fs: tddy_fs_contract::AsyncFs::new(fs),
        }
    }

    fn path(&self, session_id: &str) -> PathBuf {
        self.base_dir.join(format!("{}.session.json", session_id))
    }
}

#[async_trait::async_trait]
impl SessionStorage for FileSessionStorage {
    async fn save(
        &self,
        session: &Session,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let path = self.path(&session.id);
        self.fs.create_dir_all(path.parent().unwrap()).await?;
        let json = serde_json::to_string_pretty(session)?;
        self.fs.write(path, json.into_bytes()).await?;
        Ok(())
    }

    async fn get(
        &self,
        session_id: &str,
    ) -> Result<Option<Session>, Box<dyn std::error::Error + Send + Sync>> {
        let path = self.path(session_id);
        if !self.fs.exists(&path).await {
            return Ok(None);
        }
        let json = self.fs.read_to_string(path).await?;
        let session: Session = serde_json::from_str(&json)?;
        Ok(Some(session))
    }

    async fn delete(
        &self,
        session_id: &str,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let path = self.path(session_id);
        if self.fs.exists(&path).await {
            self.fs.remove_file(path).await?;
        }
        Ok(())
    }
}
