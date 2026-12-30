use std::path::Path;

use tddy_service_interface::proto::session::{
    AttachmentMaterializationProgress, SessionAttachment,
};

use crate::api::attachment_progress::AttachmentProgressSink;

/// Best-effort removal of partial attachment files after a failed materialization, through the
/// filesystem port.
pub fn cleanup_materialized_attachments_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    written: &[SessionAttachment],
) {
    let attachments_dir = tddy_workflow::session_attachments_root(session_dir);
    for basename in written.iter().map(|a| &a.basename) {
        let path = attachments_dir.join(basename);
        // `metadata_follow`, as before: `is_file` follows a link.
        if !matches!(
            fs.metadata_follow(&path),
            Ok(m) if m.kind == tddy_fs_contract::FsKind::File
        ) {
            continue;
        }
        if let Err(e) = fs.remove_file(&path) {
            log::warn!("cleanup_materialized_attachments: remove {path:?} failed: {e}");
        }
    }
}

/// On-disk size of a just-materialized attachment, through the filesystem port. An unreadable
/// entry reports 0 rather than failing the start — the bytes are already written, and this value
/// only feeds a progress event.
pub fn attachment_size_bytes_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    basename: &str,
) -> u64 {
    fs.metadata_follow(&tddy_workflow::session_attachments_root(session_dir).join(basename))
        .map(|m| m.len)
        .unwrap_or(0)
}

/// The attachment currently being materialized, bound to where its progress goes.
///
/// A source whose bytes arrive over time reports through this **as they arrive**, so a row's
/// progress bar moves during the transfer. That is not cosmetic: a forwarded stream terminates a
/// relay that goes [`crate::livekit_peer_discovery::PEER_FORWARD_STREAM_IDLE_TIMEOUT`] without a
/// frame, so reporting only once an attachment has fully landed would leave that per-frame deadline
/// covering a whole cross-host transfer.
pub struct AttachmentProgressReporter<'a> {
    pub sink: &'a AttachmentProgressSink,
    pub basename: &'a str,
    pub attachment_index: u32,
    pub attachment_count: u32,
}

impl AttachmentProgressReporter<'_> {
    pub fn report(&self, bytes_done: u64, bytes_total: u64) {
        self.sink.report(AttachmentMaterializationProgress {
            basename: self.basename.to_string(),
            attachment_index: self.attachment_index,
            attachment_count: self.attachment_count,
            bytes_done,
            bytes_total,
        });
    }
}
