use crate::session_room::checkout_measurement::attachment_basenames;
use crate::session_room::checkout_measurement::MeasuredWorktree;
use crate::session_room::checkout_measurement::{Measurement, WorktreeSource};
use std::path::PathBuf;
use std::sync::Arc;
use tddy_daemon_extensions::split_rooms::{RemoteSnapshotSource, SessionTokenMinter};
use tddy_daemon_kernel::config::DaemonConfig;

/// The LiveKit deployment this daemon can host rooms on.
pub(super) struct LiveKitCredentials {
    pub(super) url: String,
    pub(super) api_key: String,
    pub(super) api_secret: String,
    pub(super) ice_gathering: tddy_daemon_kernel::config::IceGathering,
}

impl LiveKitCredentials {
    /// All three or nothing: a daemon holding two of them can neither create a room nor mint a
    /// token for one, so a partial configuration is read as an unconfigured one rather than as a
    /// host that fails halfway through every session start.
    pub(super) fn from_config(config: &DaemonConfig) -> Option<Self> {
        fn configured(field: &Option<String>) -> Option<String> {
            field
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        }
        let livekit = config.livekit.as_ref()?;
        Some(Self {
            url: configured(&livekit.url)?,
            api_key: configured(&livekit.api_key)?,
            api_secret: configured(&livekit.api_secret)?,
            ice_gathering: livekit.ice_gathering,
        })
    }
}

/// A checkout on another daemon, measured by asking it.
///
/// The facilitating daemon hosts the room but holds no files under split placement, so one poll is
/// one `GetWorktreeSnapshot` round trip to the codebase daemon, which runs the very same
/// measurement against its own filesystem. Deliberately one call rather than three: assembling the
/// snapshot where the files are means a split placement costs latency and never a different answer.
pub struct RemoteCheckout {
    /// Where the session's attachments are listed.
    pub(super) fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    /// The RPC surface used to reach the peer — this daemon's own service, which routes on
    /// `daemon_instance_id` exactly as a tool call does.
    pub(super) service: Arc<dyn RemoteSnapshotSource>,
    /// The session on the *codebase* daemon whose `repo_path` is the checkout: for a split session
    /// that is the paired `workspace` session, never the agent's own id.
    pub(super) codebase_session_id: String,
    pub(super) codebase_instance_id: String,
    /// Where each poll's credential comes from, rather than one credential held for the session:
    /// see [`SessionTokenMinter`].
    pub(super) token_minter: Arc<dyn SessionTokenMinter>,
    /// The local session dir, because attachments live with the agent (PRD FR10) and are therefore
    /// measured here rather than fetched from the peer.
    pub(super) session_dir: PathBuf,
}

impl RemoteCheckout {
    pub fn new(
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
        service: Arc<dyn RemoteSnapshotSource>,
        codebase_session_id: String,
        codebase_instance_id: String,
        token_minter: Arc<dyn SessionTokenMinter>,
        session_dir: PathBuf,
    ) -> Self {
        Self {
            fs,
            service,
            codebase_session_id,
            codebase_instance_id,
            token_minter,
            session_dir,
        }
    }
}

#[async_trait::async_trait]
impl WorktreeSource for RemoteCheckout {
    /// A peer that cannot be reached costs this room a tick, never a wrong answer.
    ///
    /// `Unavailable` rather than an empty snapshot on purpose: an empty `head_commit` differs from
    /// the previous one, so reporting it would broadcast a `commit` event to the empty sha every
    /// time the network hiccuped.
    ///
    /// The credential is minted per poll ([`SessionTokenMinter`]), so a room stays able to measure
    /// for as long as it runs instead of for one token's lifetime.
    async fn measure(&self) -> Measurement {
        let session_token = self.token_minter.mint();
        match self
            .service
            .snapshot(
                &session_token,
                &self.codebase_session_id,
                &self.codebase_instance_id,
            )
            .await
        {
            Ok(snapshot) => Measurement::Taken(MeasuredWorktree {
                snapshot,
                attachments: attachment_basenames(&*self.fs, &self.session_dir),
            }),
            Err(status) => {
                log::debug!(
                    "session_room: measuring session {} on daemon {} failed: {status}",
                    self.codebase_session_id,
                    self.codebase_instance_id
                );
                Measurement::Unavailable
            }
        }
    }
}
