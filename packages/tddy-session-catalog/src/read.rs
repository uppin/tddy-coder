//! Per-session catalog handle, the process-global registry, and the block-until-populate read path.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use dashmap::DashMap;
use once_cell::sync::Lazy;
use sqlx::SqlitePool;
use tddy_session_catalog_api::api::{BuildTargetListing, SessionCatalogSources, SessionCatalogs};
use tddy_task_api::api::{Retention, TaskHandle, TaskLabels, TaskSpec, Tasks};

use super::entry::CatalogEntry;
use super::error::CatalogError;
use super::populate::{self, PopulateCatalogTask};
use super::provider::{build_catalog_provider, BuildCatalogProvider};
use super::store;
use tddy_session_store_api::api::session_actions::{
    ActionListResult, ActionSummaryLister, DiscoveryQuery,
};

/// The catalog database filename within a session directory.
pub const CATALOG_DB_FILENAME: &str = "catalog.db";

/// Path to the catalog database for a session directory: `<session_dir>/catalog.db`.
pub fn catalog_db_path(session_dir: &Path) -> PathBuf {
    session_dir.join(CATALOG_DB_FILENAME)
}

/// What [`SessionCatalog::open_and_populate_on`] populates a session's catalog from, and on.
pub struct CatalogSources<'a> {
    /// The filesystem the session directory is canonicalised on, to register the catalog.
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
    /// The repository whose manifests and build targets are listed, when the session has one.
    pub repo_root: Option<&'a Path>,
    pub tddy_data_dir: &'a Path,
    /// Where the populate task is spawned.
    pub tasks: &'a dyn Tasks,
    pub session_id: &'a str,
    pub build_provider: Option<Arc<dyn BuildCatalogProvider>>,
    /// Discovers the action manifests.
    pub actions: Arc<dyn ActionSummaryLister>,
}

/// A per-session catalog: its sqlite pool plus the optional populate task the first read awaits.
pub struct SessionCatalog {
    pool: SqlitePool,
    /// Populate task handle; `None` when the catalog was opened without a scan (e.g. tests, or a
    /// cross-process reader). Reads await this to terminal before querying.
    populate: Mutex<Option<Arc<TaskHandle>>>,
}

/// Process-global registry of per-session catalogs, keyed by canonical session dir.
static CATALOG: Lazy<DashMap<PathBuf, Arc<SessionCatalog>>> = Lazy::new(DashMap::new);

impl SessionCatalog {
    /// Borrow the underlying pool (for advanced/store-level access in tests).
    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// The populate task handle, if this catalog was opened with a scan.
    pub fn populate_handle(&self) -> Option<Arc<TaskHandle>> {
        self.populate.lock().unwrap().clone()
    }

    /// Open (creating if missing) a catalog at `db_path` with **no** populate task attached.
    /// Reads do not block. Used by store-level tests and cross-process readers.
    pub async fn open(db_path: &Path) -> Result<Arc<SessionCatalog>, CatalogError> {
        let pool = store::open_pool(db_path).await?;
        Ok(Arc::new(SessionCatalog {
            pool,
            populate: Mutex::new(None),
        }))
    }

    /// Open the catalog at `<session_dir>/catalog.db`, spawn the [`super::PopulateCatalogTask`]
    /// on [`CatalogSources::tasks`], register the handle in the process-global map, and return it. The scan runs
    /// asynchronously; reads block until it is terminal.
    pub async fn open_and_populate_on(
        session_dir: &Path,
        sources: CatalogSources<'_>,
    ) -> Result<Arc<SessionCatalog>, CatalogError> {
        let CatalogSources {
            fs,
            repo_root,
            tddy_data_dir,
            tasks,
            session_id,
            build_provider,
            actions,
        } = sources;
        let db = catalog_db_path(session_dir);
        let pool = store::open_pool(&db).await?;

        let task = PopulateCatalogTask {
            actions,
            pool: pool.clone(),
            session_dir: session_dir.to_path_buf(),
            repo_root: repo_root.map(Path::to_path_buf),
            tddy_data_dir: tddy_data_dir.to_path_buf(),
            build_provider,
        };
        let spec = TaskSpec {
            kind: populate::POPULATE_TASK_KIND.to_string(),
            session_id: session_id.to_string(),
            labels: TaskLabels::default(),
            retention: Retention::Default,
            channels: vec![],
            with_log: false,
        };
        let handle = tasks.spawn_with(Box::new(task), spec).await;

        let catalog = Arc::new(SessionCatalog {
            pool,
            populate: Mutex::new(Some(handle)),
        });

        CATALOG.insert(catalog_key_on(&*fs, session_dir), Arc::clone(&catalog));

        Ok(catalog)
    }

    /// Replace the entire catalog with `entries` (single transaction). Used by the populate task
    /// and by store-level tests.
    pub async fn rebuild(&self, entries: &[CatalogEntry]) -> Result<(), CatalogError> {
        store::rebuild(&self.pool, entries, &[]).await
    }

    /// Block until the populate task (if any) reaches a terminal status. Returns immediately
    /// once it has (terminal status is sticky), so repeat reads never re-block.
    async fn await_populate(&self) {
        let handle = self.populate.lock().unwrap().clone();
        if let Some(h) = handle {
            let mut rx = h.status_watch();
            let _ = rx.wait_for(|s| s.is_terminal()).await;
        }
    }

    /// List catalog entries matching `query`. Blocks until the populate task (if any) is terminal,
    /// then reads; subsequent reads never re-block (terminal status is sticky).
    pub async fn list(&self, query: &DiscoveryQuery) -> Result<ActionListResult, CatalogError> {
        self.await_populate().await;
        store::query(&self.pool, query).await
    }

    /// List catalog entries whose projected `package` equals `package` (the first index).
    pub async fn list_for_package(&self, package: &str) -> Result<ActionListResult, CatalogError> {
        self.await_populate().await;
        store::query_for_package(&self.pool, package).await
    }

    /// List build targets from the dedicated `build_targets` table (the rich BSP projection).
    /// Blocks until the populate task (if any) is terminal, then reads.
    pub async fn list_build_targets(
        &self,
        query: &DiscoveryQuery,
    ) -> Result<Vec<store::BuildTargetSummary>, CatalogError> {
        self.await_populate().await;
        store::list_build_targets(&self.pool, query).await
    }

    /// List build targets whose projected `package` equals `package`.
    pub async fn list_build_targets_for_package(
        &self,
        package: &str,
    ) -> Result<Vec<store::BuildTargetSummary>, CatalogError> {
        self.await_populate().await;
        store::list_build_targets_for_package(&self.pool, package).await
    }
}

/// The [`SessionCatalogs`] port over the SQLite catalog, with the process's registered build
/// provider.
pub struct SqliteSessionCatalogs;

#[async_trait]
impl SessionCatalogs for SqliteSessionCatalogs {
    async fn open_and_populate(
        &self,
        session_dir: &Path,
        sources: SessionCatalogSources<'_>,
    ) -> Result<Arc<dyn BuildTargetListing>, String> {
        let SessionCatalogSources {
            fs,
            repo_root,
            tddy_data_dir,
            tasks,
            session_id,
            actions,
        } = sources;
        let catalog = SessionCatalog::open_and_populate_on(
            session_dir,
            CatalogSources {
                fs,
                repo_root,
                tddy_data_dir,
                tasks,
                session_id,
                build_provider: build_catalog_provider(),
                actions,
            },
        )
        .await
        .map_err(|e| e.to_string())?;
        Ok(catalog)
    }

    async fn populate(
        &self,
        session_dir: &Path,
        sources: SessionCatalogSources<'_>,
    ) -> Result<(), String> {
        let SessionCatalogSources {
            fs: _,
            repo_root,
            tddy_data_dir,
            tasks,
            session_id,
            actions,
        } = sources;
        let pool = store::open_pool(&catalog_db_path(session_dir))
            .await
            .map_err(|e| e.to_string())?;
        let task = PopulateCatalogTask {
            actions,
            pool,
            session_dir: session_dir.to_path_buf(),
            repo_root: repo_root.map(Path::to_path_buf),
            tddy_data_dir: tddy_data_dir.to_path_buf(),
            build_provider: build_catalog_provider(),
        };
        let handle = tasks
            .spawn_with(
                Box::new(task),
                TaskSpec {
                    kind: populate::POPULATE_TASK_KIND.to_string(),
                    session_id: session_id.to_string(),
                    ..TaskSpec::default()
                },
            )
            .await;
        // The caller's runtime has to stay alive until the scan commits `catalog.db`.
        let mut status = handle.status_watch();
        let _ = status.wait_for(|s| s.is_terminal()).await;
        Ok(())
    }
}

#[async_trait]
impl BuildTargetListing for SessionCatalog {
    async fn list_build_targets(&self) -> Result<Vec<store::BuildTargetSummary>, String> {
        SessionCatalog::list_build_targets(self, &Default::default())
            .await
            .map_err(|e| e.to_string())
    }
}

/// Look up the registered catalog for `session_dir`, if `open_and_populate` has run for it.
///
/// Canonicalizes `session_dir` so the lookup key matches the canonical key used at insertion
/// (`open_and_populate`), regardless of symlinks / relative form / trailing slash.
pub fn session_catalog_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
) -> Option<Arc<SessionCatalog>> {
    CATALOG
        .get(&catalog_key_on(fs, session_dir))
        .map(|entry| Arc::clone(entry.value()))
}

/// The registry key for `session_dir`: its canonical form, or the path as given when it has none
/// (a session directory that does not exist yet is keyed by what it will be called).
pub fn catalog_key_on(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path) -> PathBuf {
    fs.canonicalize(session_dir)
        .unwrap_or_else(|_| session_dir.to_path_buf())
}
