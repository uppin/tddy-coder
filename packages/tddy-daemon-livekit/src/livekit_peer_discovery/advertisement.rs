use serde::Deserialize;
use std::collections::HashSet;
use tddy_host_service::multi_host::{DaemonInstanceId, EligibleDaemonInfo};

/// Payload published by a daemon so peers can show it in **ListEligibleDaemons**.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DaemonAdvertisement {
    pub instance_id: String,
    pub label: String,
    /// The daemon's base clone location (`repos_base_path`, home-relative, e.g. `repos`), surfaced
    /// so the web Projects screen can show where a project would be cloned on this host. Empty when
    /// the daemon does not advertise one (older daemons / legacy advertisements).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub repos_base_path: String,
    /// Largest single session attachment this host will serve (`max_attachment_bytes`), surfaced so
    /// the web Start-Session form can refuse an oversized document at pick time instead of after an
    /// upload. Zero when the daemon does not advertise one (older daemons / legacy advertisements),
    /// in which case the key is left off the wire so a reader cannot mistake it for a cap of zero.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub max_attachment_bytes: u64,
    /// What this host's `--workspace-tools` jail confines, surfaced so the web Start-Session form
    /// can offer the **sandboxed codebase** placement — and say what it does not guarantee.
    ///
    /// `None` is a host that does not serve the placement at all: either an older daemon that
    /// predates the key, or one whose OS has no sandbox backend
    /// (`workspace_sandbox_platform_support`). The key is left off the wire entirely in that case,
    /// so a reader cannot mistake "absent" for "present and confines nothing" — the control is
    /// then disabled with the reason rather than offered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandboxed_codebase: Option<SandboxedCodebaseSupport>,
    /// The id of the Ed25519 key this daemon signs session tokens with, so a peer holding one of
    /// its tokens knows which advertised key to verify it against. Empty when the daemon does not
    /// advertise one, in which case a peer cannot verify its tokens and must reject them rather
    /// than guess.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub signing_key_id: String,
    /// That key's public half, SPKI DER in base64url without padding.
    ///
    /// Carried as an opaque string rather than a key type on purpose: this crate advertises the
    /// bytes and parses none of them, which is what keeps the identity boundary off its dependency
    /// path — see its `dependency_boundary_unit`. Whoever verifies a token decodes this.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub signing_public_key: String,
}

/// What a host's workspace jail actually confines, as that host advertises it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, Deserialize)]
pub struct SandboxedCodebaseSupport {
    /// Whether the jail confines filesystem writes outside the checkout.
    ///
    /// **True on macOS**, where Seatbelt denies paths outside the two trees the jail holds.
    /// **False on Linux**, where the cgroups jail shares the host filesystem root — the minimal
    /// read-only root with `pivot_root` is unbuilt
    /// (`docs/dev/todo/2026-06-28-tddy-sandbox-cgroups.md`) — so it confines process and network
    /// but not writes. The web turns this boolean into the caveat it shows beside the control:
    /// getting it backwards would promise confinement the kernel does not give.
    pub confines_filesystem: bool,
}

/// The placement this host can serve, or `None` when its OS has no sandbox backend to hold a jail.
///
/// Read from [`tddy_daemon_sandbox::workspace_tool_sandbox::workspace_sandbox_platform_support`]
/// rather than restated from an OS string: that function is what the start path actually consults,
/// so a host advertising a placement it would then refuse is not expressible.
///
/// `pub` because the common-room advertisement is not the only place a daemon describes itself:
/// the serving daemon's own `/api/config` (and its `GetClientConfig` RPC mirror) carries the same
/// capability, for the deployment that has no common room at all. Both read this one function, so
/// the two descriptions of the same host cannot drift.
pub fn sandboxed_codebase_support() -> Option<SandboxedCodebaseSupport> {
    tddy_daemon_sandbox::workspace_tool_sandbox::workspace_sandbox_platform_support().ok()?;
    Some(SandboxedCodebaseSupport {
        confines_filesystem: cfg!(target_os = "macos"),
    })
}

/// This daemon's signing identity as it goes on the wire, ready to advertise.
///
/// Two opaque strings, deliberately: the crate that owns the keypair
/// (`tddy_daemon_auth::DaemonSigningKey`) builds this and hands it in, so the key material and the
/// crypto types stay off this crate's dependency path while the fleet still learns the key.
///
/// [`Default`] advertises no key: the advertisement then omits the pair, and peers refuse the
/// daemon's tokens rather than guess. No production daemon runs discovery without a key —
/// `runtime::build` starts the loop only for a daemon that signs — so it serves the suites that
/// exercise discovery without a signing identity.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdvertisedSigningKey {
    /// The key id, as `tddy_github::session_token_v2::KeyId` renders it.
    pub key_id: String,
    /// SPKI DER, base64url without padding.
    pub public_key: String,
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

/// A peer daemon as the common room describes it: what it advertises, plus the identity that
/// survives its restarts.
///
/// `host_id` is a **separate wire key** alongside the advertisement's own, rather than a field of
/// [`DaemonAdvertisement`], because that type is the payload the web already parses and its shape
/// is a published format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerDaemon {
    pub advertisement: DaemonAdvertisement,
    /// The daemon's identity **across restarts** — its instance id without the startup-timestamp
    /// suffix. Published so a peer can file this machine under one durable row however many times
    /// it reconnects with a fresh `instance_id`. A daemon that does not publish one (an older
    /// build) falls back to its `instance_id`, which is what it has always been filed under.
    pub host_id: String,
}

/// The JSON a daemon publishes as its common-room metadata.
///
/// `host_id` rides alongside the advertisement's keys so a reader that knows nothing about it —
/// the web, or an older daemon — sees exactly the advertisement it always saw.
#[derive(serde::Serialize)]
struct PublishedDaemonMetadata<'a> {
    #[serde(flatten)]
    advertisement: &'a DaemonAdvertisement,
    #[serde(skip_serializing_if = "str::is_empty")]
    host_id: &'a str,
}

/// The common-room metadata JSON for a daemon: its advertisement, plus its durable host id.
pub fn daemon_metadata_json(
    advertisement: &DaemonAdvertisement,
    host_id: &str,
) -> Result<String, serde_json::Error> {
    serde_json::to_string(&PublishedDaemonMetadata {
        advertisement,
        host_id,
    })
}

#[derive(Debug, Deserialize)]
struct DaemonAdvertisementWire {
    instance_id: String,
    #[serde(default)]
    host_id: String,
    label: String,
    #[serde(default)]
    repos_base_path: String,
    #[serde(default)]
    max_attachment_bytes: u64,
    #[serde(default)]
    sandboxed_codebase: Option<SandboxedCodebaseSupport>,
    // Both default: a daemon that advertises no signing key omits the pair, and its advertisement
    // must still parse — it is still a peer, it just cannot have its tokens verified.
    #[serde(default)]
    signing_key_id: String,
    #[serde(default)]
    signing_public_key: String,
}

/// Every public key advertised under `signing_key_id`, as the advertising peers published them.
///
/// The fleet's half of key distribution: a daemon verifying a peer's session token reads the
/// token's key id, then asks the common room who advertises it. Returns the base64url SPKI DER
/// exactly as advertised — decoding and verifying belong to the identity boundary, not here.
///
/// **Every** candidate, not the first: two peers can advertise one id, and only one of them can be
/// telling the truth, because an id is a digest of its key. Picking one here would let a peer that
/// re-advertises a genuine id with other bytes shadow the real key, nondeterministically, and make
/// that daemon's tokens fail fleet-wide. The identity boundary checks each against the id and keeps
/// the one that hashes to it.
///
/// An empty `signing_key_id` matches nothing, so a daemon that advertises no key cannot be
/// selected by a token that names none.
pub fn peer_signing_public_keys<'a>(
    peers: impl IntoIterator<Item = &'a PeerDaemon>,
    signing_key_id: &str,
) -> Vec<&'a str> {
    if signing_key_id.is_empty() {
        return Vec::new();
    }
    peers
        .into_iter()
        .filter(|peer| peer.advertisement.signing_key_id == signing_key_id)
        .map(|peer| peer.advertisement.signing_public_key.as_str())
        .filter(|key| !key.is_empty())
        .collect()
}

/// Parse and normalize a daemon advertisement JSON string from the discovery transport.
pub fn parse_daemon_advertisement_json(input: &str) -> Result<DaemonAdvertisement, String> {
    parse_peer_daemon_json(input).map(|peer| peer.advertisement)
}

/// Parse a peer's common-room metadata: the advertisement, and the identity it keeps across its
/// restarts.
pub fn parse_peer_daemon_json(input: &str) -> Result<PeerDaemon, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("empty advertisement JSON".to_string());
    }
    let w: DaemonAdvertisementWire = serde_json::from_str(trimmed).map_err(|e| e.to_string())?;
    let instance_id = w.instance_id.trim().to_string();
    let label = w.label.trim().to_string();
    let repos_base_path = w.repos_base_path.trim().to_string();
    if instance_id.is_empty() {
        return Err("advertisement instance_id is empty".to_string());
    }
    if label.is_empty() {
        return Err("advertisement label is empty".to_string());
    }
    // Metadata without a durable id predates the key; the instance id is what such a peer has
    // always been filed under, so falling back to it changes nothing for it.
    let host_id = match w.host_id.trim() {
        "" => instance_id.clone(),
        declared => declared.to_string(),
    };
    Ok(PeerDaemon {
        advertisement: DaemonAdvertisement {
            instance_id,
            label,
            repos_base_path,
            max_attachment_bytes: w.max_attachment_bytes,
            sandboxed_codebase: w.sandboxed_codebase,
            signing_key_id: w.signing_key_id.trim().to_string(),
            signing_public_key: w.signing_public_key.trim().to_string(),
        },
        host_id,
    })
}

/// Merge the local row with discovered peers: **local first**, no duplicate `instance_id`, non-empty ids/labels.
pub fn merge_discovered_peers_ordered(
    local: EligibleDaemonInfo,
    remote: Vec<EligibleDaemonInfo>,
) -> Result<Vec<EligibleDaemonInfo>, String> {
    let local_id = local.instance_id.0.trim().to_string();
    if local_id.is_empty() {
        return Err("local instance_id is empty".to_string());
    }
    let mut seen: HashSet<String> = HashSet::new();
    seen.insert(local_id.clone());
    let mut out = vec![local];
    for r in remote {
        let id = r.instance_id.0.trim().to_string();
        if id.is_empty() || id == local_id {
            continue;
        }
        let label = r.label.trim().to_string();
        if label.is_empty() {
            continue;
        }
        if seen.insert(id.clone()) {
            out.push(EligibleDaemonInfo {
                instance_id: DaemonInstanceId(id),
                label,
            });
        }
    }
    Ok(out)
}
