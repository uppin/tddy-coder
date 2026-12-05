use crate::library::VmLibrary;
use crate::qemu::uefi_firmware_for;
use crate::run_record::{VmRunRecord, RUN_RECORD_FILE};
use crate::vm::{PortForward, Vm, VmAccel, VmArch, VmConfig, VmError, VmLogin};
use crate::vm_manifest::{LoginPolicy, RunPolicy, VmManifest};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct VmSpec {
    pub name: String,
    pub build_target: Option<String>,
    pub image_path: Option<String>,
    pub port_forwards: Vec<PortForward>,
    pub ssh_host_port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VmState {
    Defined,
    Booting,
    Running,
    Stopped,
    Error(String),
}

/// Handle to a running VM kept in the registry.
pub(crate) struct VmHandle {
    pub(crate) state: VmState,
    pub(crate) running: Option<crate::vm::RunningVm>,
}

impl VmHandle {
    /// A freshly defined, not-yet-started handle.
    fn defined() -> Self {
        Self {
            state: VmState::Defined,
            running: None,
        }
    }
}

/// Where a [`VmManager`]'s specs are persisted: the original single shared JSON file,
/// or the new per-VM manifest library (source of truth going forward — see
/// [`VmManager::from_library`]).
enum Storage {
    Json(PathBuf),
    Library(VmLibrary),
}

pub struct VmManager {
    storage: Storage,
    backend: Arc<dyn Vm>,
    pub(crate) vms: Mutex<HashMap<String, (VmSpec, VmHandle)>>,
    pub(crate) fs: std::sync::Arc<dyn tddy_fs::Fs>,
}

impl VmManager {
    pub fn new(state_file: &Path, backend: Box<dyn Vm>) -> Self {
        Self::with_fs(state_file, backend, std::sync::Arc::new(tddy_fs::DiskFs))
    }

    /// [`VmManager::new`] with the filesystem port the state file runs through.
    pub fn with_fs(
        state_file: &Path,
        backend: Box<dyn Vm>,
        fs: std::sync::Arc<dyn tddy_fs::Fs>,
    ) -> Self {
        let vms = if fs.exists(state_file) {
            if let Ok(json) = fs.read_to_string(state_file) {
                if let Ok(specs) = serde_json::from_str::<Vec<VmSpec>>(&json) {
                    specs
                        .into_iter()
                        .map(|spec| {
                            (
                                spec.name.clone(),
                                (
                                    spec,
                                    VmHandle {
                                        state: VmState::Defined,
                                        running: None,
                                    },
                                ),
                            )
                        })
                        .collect()
                } else {
                    HashMap::new()
                }
            } else {
                HashMap::new()
            }
        } else {
            HashMap::new()
        };
        Self {
            storage: Storage::Json(state_file.to_path_buf()),
            backend: Arc::from(backend),
            vms: Mutex::new(vms),
            fs,
        }
    }

    /// Construct a `VmManager` backed by a [`VmLibrary`] — per-VM `manifest.yaml` files
    /// are the source of truth, superseding the single shared JSON state file.
    /// `VmSpec` remains the in-memory/RPC DTO; specs are mapped to/from
    /// [`crate::vm_manifest::VmManifest`] when reading or writing the library.
    pub fn from_library(library: VmLibrary, backend: Box<dyn Vm>) -> Self {
        let vms = Self::load_from_library(&library);
        Self {
            fs: library.fs_handle(),
            storage: Storage::Library(library),
            backend: Arc::from(backend),
            vms: Mutex::new(vms),
        }
    }

    fn load_from_library(library: &VmLibrary) -> HashMap<String, (VmSpec, VmHandle)> {
        let manifests = library.list_manifests().unwrap_or_else(|e| {
            log::error!(
                "VmManager: failed to load manifests from library {}: {e}",
                library.root().display()
            );
            Vec::new()
        });
        manifests
            .into_iter()
            .map(|manifest| {
                let spec = vm_spec_from_manifest(library, &manifest);
                (spec.name.clone(), (spec, VmHandle::defined()))
            })
            .collect()
    }

    pub async fn define(&self, spec: VmSpec) -> Result<(), VmError> {
        let mut vms = self.vms.lock().await;
        if vms.contains_key(&spec.name) {
            return Err(VmError::AlreadyExists(spec.name.clone()));
        }
        match &self.storage {
            Storage::Json(path) => {
                vms.insert(spec.name.clone(), (spec, VmHandle::defined()));
                self.persist_json(path, &vms);
            }
            Storage::Library(library) => {
                self.write_spec_to_library(library, &spec);
                vms.insert(spec.name.clone(), (spec, VmHandle::defined()));
            }
        }
        Ok(())
    }

    fn write_spec_to_library(&self, library: &VmLibrary, spec: &VmSpec) {
        let manifest = vm_manifest_from_spec(spec);
        if let Err(e) = library.write_manifest(&manifest) {
            log::error!(
                "VmManager: failed to write manifest for '{}' to library {}: {e}",
                spec.name,
                library.root().display()
            );
        }
    }

    pub async fn list(&self) -> Vec<(VmSpec, VmState)> {
        let vms = self.vms.lock().await;
        vms.values()
            .map(|(spec, handle)| (spec.clone(), handle.state.clone()))
            .collect()
    }

    /// The [`VmLibrary`] this manager is backed by, or `None` for a JSON-backed one. Only
    /// the library-backed shape supports prepared bases; see [`VmManager::from_library`].
    pub fn library(&self) -> Option<&VmLibrary> {
        match &self.storage {
            Storage::Library(library) => Some(library),
            Storage::Json(_) => None,
        }
    }

    /// Where a VM's own runtime state — currently just its writable UEFI variables store —
    /// lives: its library directory, or a directory beside the JSON state file when this
    /// manager has no library.
    pub(crate) fn vm_state_dir(&self, name: &str) -> PathBuf {
        match &self.storage {
            Storage::Library(library) => library.vm_dir(name),
            Storage::Json(state_file) => state_file
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(name),
        }
    }

    /// Create `vm/<name>/` from the prepared base named in `manifest` — mutable overlay,
    /// per-VM SSH keypair, and `manifest.yaml` — and register the VM in memory so
    /// `start`/`status`/`list` see it without reloading the library. Returns the overlay path.
    ///
    /// A prepared base that is not in the library is an error naming it, rather than an
    /// overlay chained onto a backing file that does not exist.
    pub async fn create_from_prepared_base(
        &self,
        manifest: &VmManifest,
    ) -> Result<PathBuf, VmError> {
        let library = self.library().ok_or_else(|| {
            VmError::InvalidState(
                "this VM manager is not backed by a VM & Image Library, so it has no prepared \
                 bases to create from"
                    .to_string(),
            )
        })?;
        let prepared_base = manifest.prepared_base.as_ref().ok_or_else(|| {
            VmError::InvalidState(
                "create_from_prepared_base requires manifest.prepared_base to be set".to_string(),
            )
        })?;
        let prepared_base_path = library
            .prepared_base_dir()
            .join(format!("{prepared_base}.qcow2"));
        if !prepared_base_path.exists() {
            return Err(VmError::NotFound(format!(
                "prepared base '{prepared_base}' — no image at {}",
                prepared_base_path.display()
            )));
        }

        let mut vms = self.vms.lock().await;
        if vms.contains_key(&manifest.name) {
            return Err(VmError::AlreadyExists(manifest.name.clone()));
        }
        let overlay_path = library.create_vm(manifest).await?;
        let persisted = library.read_manifest(&manifest.name)?;
        let spec = vm_spec_from_manifest(library, &persisted);
        vms.insert(spec.name.clone(), (spec, VmHandle::defined()));
        Ok(overlay_path)
    }

    /// The manifest describing how `spec`'s VM is run: the persisted one in library mode,
    /// or the one the spec itself maps to in JSON mode, which has no per-VM manifest file.
    ///
    /// An unreadable or unparseable `manifest.yaml` is an error, never a spec-derived
    /// substitute: that substitute logs in as `root` with no key and its own resources, so
    /// silently using it would turn a corrupt manifest into an unexplainable SSH failure
    /// much later.
    pub(crate) fn run_manifest_for(&self, spec: &VmSpec) -> Result<VmManifest, VmError> {
        match &self.storage {
            Storage::Library(library) => library.read_manifest(&spec.name),
            Storage::Json(_) => Ok(vm_manifest_from_spec(spec)),
        }
    }

    /// The NoCloud seed ISO a boot of `name` attaches as a cdrom, or `None` for a VM that
    /// has none.
    ///
    /// `manifest.prepared_base` is the discriminator, and it is exact: a manifest naming a
    /// prepared base is one [`VmLibrary::create_vm`] built, which generated the VM's keypair
    /// and wrote the seed authorizing it at [`VmLibrary::vm_seed_iso_path`]. Nothing between
    /// the prepared base's own bake and this VM re-renders that base's authorized key, so
    /// without the seed the host holds no key the guest accepts — and `qemu.rs` offers only
    /// the manifest's key (`IdentitiesOnly=yes`, `BatchMode=yes`), so there is nothing else
    /// to fall back to. A manifest naming an `image_path` instead references an image this
    /// library did not provision; it has no seed, and naming one would fail the boot.
    ///
    /// Deliberately does not check that the seed is on disk: a prepared-base VM whose seed is
    /// missing is a broken VM, and QEMU refusing to open the cdrom says so, where skipping it
    /// would instead produce an unexplainable SSH failure minutes later.
    fn login_seed_iso_for(&self, name: &str, manifest: &VmManifest) -> Option<String> {
        match (&self.storage, &manifest.prepared_base) {
            (Storage::Library(library), Some(_)) => {
                Some(library.vm_seed_iso_path(name).display().to_string())
            }
            _ => None,
        }
    }

    pub async fn start(&self, name: &str) -> Result<(), VmError> {
        // Extract what we need and update state to Booting, then release lock
        let config = {
            let mut vms = self.vms.lock().await;
            let (spec, handle) = vms
                .get_mut(name)
                .ok_or_else(|| VmError::NotFound(name.to_string()))?;

            if matches!(handle.state, VmState::Booting | VmState::Running) {
                return Err(VmError::InvalidState(format!(
                    "VM '{}' is already {:?}",
                    name, handle.state
                )));
            }

            let image_path = if let Some(path) = spec.image_path.clone() {
                path
            } else if spec.build_target.is_some() {
                return Err(VmError::InvalidState(
                    "build_target not yet supported by start; use image_path".to_string(),
                ));
            } else {
                return Err(VmError::InvalidState(
                    "no image_path or build_target set on spec".to_string(),
                ));
            };

            let manifest = self.run_manifest_for(spec)?;
            // Resolved before the state moves to Booting: an unresolvable firmware image is
            // a failed start, and the VM must be left as it was rather than stuck Booting.
            let firmware = uefi_firmware_for(manifest.run.arch, &self.vm_state_dir(name), name)?;
            let seed_iso = self.login_seed_iso_for(name, &manifest);

            handle.state = VmState::Booting;

            VmConfig {
                qcow2_path: image_path,
                extra_hostfwd: manifest.run.port_forwards.clone(),
                ssh_host_port: manifest.run.ssh_host_port,
                arch: manifest.run.arch,
                accel: manifest.run.accel,
                memory: manifest.run.memory.clone(),
                cpus: manifest.run.cpus,
                firmware,
                login: VmLogin {
                    username: manifest.login.username.clone(),
                    private_key_path: manifest.login.ssh_private_key.clone(),
                },
                seed_iso,
                nine_p_shares: vec![],
            }
        };

        // Call async backend without holding the lock
        let running_vm = match self.backend.boot(&config).await {
            Ok(running_vm) => running_vm,
            // A VM left in `Booting` can never be started or stopped again — both reject
            // that state — so a failed boot records the reason and leaves the VM startable,
            // the same way `stop` records its own failures.
            Err(e) => {
                self.mark_error(name, &e).await;
                return Err(e);
            }
        };

        // Re-lock and update state
        let mut vms = self.vms.lock().await;
        let (_, handle) = vms
            .get_mut(name)
            .ok_or_else(|| VmError::NotFound(name.to_string()))?;
        handle.state = VmState::Running;
        handle.running = Some(running_vm);
        if let Some(running) = handle.running.as_ref() {
            let record = VmRunRecord {
                pid: running.pid,
                monitor_socket: running.monitor_socket.clone(),
                ssh_host_port: running.ssh_host_port,
            };
            self.write_run_record(name, &record);
        }

        Ok(())
    }

    /// Path of `name`'s run record beside its other runtime state.
    pub(crate) fn run_record_path(&self, name: &str) -> PathBuf {
        self.vm_state_dir(name).join(RUN_RECORD_FILE)
    }

    /// Persist `record` for a freshly started VM, creating its state dir when needed.
    /// A failure is logged, never returned: the VM is already running, and failing the
    /// start for it would leave a running VM the caller believes failed to boot.
    fn write_run_record(&self, name: &str, record: &VmRunRecord) {
        let dir = self.vm_state_dir(name);
        if let Err(e) = self.fs.create_dir_all(&dir) {
            log::error!(
                "VmManager: failed to create state dir {}: {e}",
                dir.display()
            );
            return;
        }
        let path = dir.join(RUN_RECORD_FILE);
        match serde_json::to_string_pretty(record) {
            Ok(json) => {
                if let Err(e) = self.fs.write(&path, json.as_bytes()) {
                    log::error!(
                        "VmManager: failed to write run record to {}: {e}",
                        path.display()
                    );
                }
            }
            Err(e) => {
                log::error!("VmManager: failed to serialize run record for '{name}': {e}");
            }
        }
    }

    /// Drop `name`'s run record after a successful stop. A missing record is fine —
    /// the write may have failed while the VM itself still ran — anything else is logged.
    pub(crate) fn remove_run_record(&self, name: &str) {
        let path = self.run_record_path(name);
        if let Err(e) = self.fs.remove_file(&path) {
            if e.kind() != std::io::ErrorKind::NotFound {
                log::error!(
                    "VmManager: failed to remove run record {}: {e}",
                    path.display()
                );
            }
        }
    }

    /// Record `e` as the VM's state. Used on backend failures, where the VM must not be
    /// left in a transitional state no later call can leave.
    async fn mark_error(&self, name: &str, e: &VmError) {
        let mut vms = self.vms.lock().await;
        if let Some((_, handle)) = vms.get_mut(name) {
            handle.state = VmState::Error(e.to_string());
        }
    }

    pub async fn stop(&self, name: &str) -> Result<(), VmError> {
        // Take the RunningVm out and verify state, then release lock
        let running_vm = {
            let mut vms = self.vms.lock().await;
            let (_, handle) = vms
                .get_mut(name)
                .ok_or_else(|| VmError::NotFound(name.to_string()))?;

            if handle.state != VmState::Running {
                return Err(VmError::InvalidState(format!(
                    "VM '{}' is not running",
                    name
                )));
            }

            handle.running.take().ok_or_else(|| {
                VmError::InvalidState(format!("VM '{}' has no running handle", name))
            })?
        };

        // Call async backend without holding the lock
        match self.backend.shutdown(running_vm).await {
            Ok(()) => {
                let mut vms = self.vms.lock().await;
                if let Some((_, handle)) = vms.get_mut(name) {
                    handle.state = VmState::Stopped;
                }
                self.remove_run_record(name);
                Ok(())
            }
            Err(e) => {
                self.mark_error(name, &e).await;
                Err(e)
            }
        }
    }

    pub async fn status(&self, name: &str) -> Result<VmState, VmError> {
        let vms = self.vms.lock().await;
        let (_, handle) = vms
            .get(name)
            .ok_or_else(|| VmError::NotFound(name.to_string()))?;
        Ok(handle.state.clone())
    }

    pub async fn remove(&self, name: &str) -> Result<(), VmError> {
        let mut vms = self.vms.lock().await;
        let (_, handle) = vms
            .get(name)
            .ok_or_else(|| VmError::NotFound(name.to_string()))?;

        if handle.state == VmState::Running {
            return Err(VmError::InvalidState(
                "cannot remove a running VM".to_string(),
            ));
        }

        vms.remove(name);
        match &self.storage {
            Storage::Json(path) => self.persist_json(path, &vms),
            Storage::Library(library) => self.remove_from_library(library, name),
        }
        Ok(())
    }

    fn remove_from_library(&self, library: &VmLibrary, name: &str) {
        if let Err(e) = library.remove_vm(name) {
            log::error!(
                "VmManager: failed to remove '{name}' from library {}: {e}",
                library.root().display()
            );
        }
    }

    fn persist_json(&self, state_file: &Path, vms: &HashMap<String, (VmSpec, VmHandle)>) {
        let specs: Vec<&VmSpec> = vms.values().map(|(spec, _)| spec).collect();
        if let Ok(json) = serde_json::to_string_pretty(&specs) {
            if let Err(e) = self.fs.write(state_file, json.as_bytes()) {
                log::error!(
                    "VmManager: failed to persist state to {}: {e}",
                    state_file.display()
                );
            }
        }
    }
}

/// Map a loaded [`VmManifest`] to the in-memory/RPC [`VmSpec`] DTO. A manifest with
/// `prepared_base` set (rather than a direct `image_path`) resolves to the overlay
/// `create_vm` would have produced at `vm/<name>/<name>.qcow2` — the manifest itself
/// does not duplicate that derived path.
fn vm_spec_from_manifest(library: &VmLibrary, manifest: &VmManifest) -> VmSpec {
    let image_path = manifest.image_path.clone().or_else(|| {
        manifest.prepared_base.as_ref().map(|_| {
            library
                .vm_dir(&manifest.name)
                .join(format!("{}.qcow2", manifest.name))
                .to_string_lossy()
                .into_owned()
        })
    });
    VmSpec {
        name: manifest.name.clone(),
        build_target: None,
        image_path,
        port_forwards: manifest.run.port_forwards.clone(),
        ssh_host_port: manifest.run.ssh_host_port,
    }
}

/// Map a [`VmSpec`] to a [`VmManifest`] for persistence via `VmManager::define`'s
/// library-mode path. This is the direct-`image_path` shape (mirrors the JSON-backed
/// contract); the richer `prepared_base`-driven shape is populated separately by
/// [`VmLibrary::create_vm`], not through this generic spec mapping.
fn vm_manifest_from_spec(spec: &VmSpec) -> VmManifest {
    VmManifest {
        name: spec.name.clone(),
        prepared_base: None,
        image_path: spec.image_path.clone(),
        run: RunPolicy {
            memory: "2048M".to_string(),
            cpus: 2,
            disk_size: "20G".to_string(),
            ssh_host_port: spec.ssh_host_port,
            port_forwards: spec.port_forwards.clone(),
            arch: VmArch::host(),
            accel: VmAccel::host_default(),
        },
        login: LoginPolicy {
            // A directly-supplied image is not one this library provisioned, so there is no
            // per-VM keypair to name and root is the only login it can be assumed to have.
            username: "root".to_string(),
            ssh_private_key: None,
            ssh_public_key: None,
        },
    }
}
