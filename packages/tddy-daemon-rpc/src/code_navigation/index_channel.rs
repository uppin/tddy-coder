//! Reaching the index daemon: whether a worktree has an index, the channel's source, and the client
//! dialled on it, with the refusals each gives.

use std::path::Path;
use std::sync::Arc;

use tddy_index_daemon::proto::tonic_code_index::code_index_service_client::CodeIndexServiceClient;
use tddy_rpc::Status;
use tonic::transport::Channel;

use super::{IndexChannelError, IndexChannelSource, SupportRegistry};

/// `UNAVAILABLE`, naming why the index daemon's channel could not be had.
pub(crate) fn index_daemon_unavailable(err: &IndexChannelError) -> Status {
    Status::unavailable(index_daemon_error(err))
}

/// Why the index daemon's channel could not be had, as one line.
pub(crate) fn index_daemon_error(err: &IndexChannelError) -> String {
    format!("index daemon: {err}")
}

/// Whether `root` has a code index: what [`tddy_index_daemon::serves_workspace`] answers for the
/// host's `supports` (`None`: no extension language registered, so a Rust workspace only). The one
/// question every caller here asks before warming a worktree, following it, or reporting it `NONE`.
pub(crate) fn has_an_index(
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    supports: Option<&SupportRegistry>,
) -> bool {
    tddy_index_daemon::serves_workspace(fs, root, supports)
}

/// A client on the index daemon's channel — dialling it starts the index daemon on first use — or
/// `FAILED_PRECONDITION` when this daemon has no `index_daemon:` section.
pub(crate) async fn connect_index(
    index_daemon: Option<&Arc<dyn IndexChannelSource>>,
) -> Result<CodeIndexServiceClient<Channel>, Status> {
    let channel = index_source(index_daemon)?
        .connect()
        .await
        .map_err(|err| index_daemon_unavailable(&err))?;
    Ok(CodeIndexServiceClient::new(channel))
}

/// The index daemon's source, or `FAILED_PRECONDITION` when this daemon has no `index_daemon:`
/// section.
pub(crate) fn index_source(
    index_daemon: Option<&Arc<dyn IndexChannelSource>>,
) -> Result<&Arc<dyn IndexChannelSource>, Status> {
    index_daemon.ok_or_else(|| {
        Status::failed_precondition(
            "code navigation needs the index daemon, and this daemon has no `index_daemon:` \
             configuration section",
        )
    })
}
