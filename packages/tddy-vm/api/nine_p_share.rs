//! A host directory shared into a guest.

/// A host directory exported into the guest over virtio-9p.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NinePShare {
    /// The directory on the host to export.
    pub host_path: String,
    /// The tag the guest mounts it by (`mount -t 9p <mount_tag> …`).
    pub mount_tag: String,
    /// Whether the guest may write through the share.
    pub writable: bool,
}
