//! The interface of `tddy-livekit`: the limits its callers share.

/// Safe upper bound for a single LiveKit data-channel message. Stays under the ~64 KB SCTP
/// negotiated maximum with headroom for the frame header.
pub const MAX_CHUNK_FRAME_BYTES: usize = 60_000;

/// Largest payload a single broadcast may carry.
///
/// Well under the ~64 KB the SCTP data channel negotiates (see `tddy_livekit::chunking`), because the
/// budget here is not "what fits on the wire" but "what a snapshot-shaped event should ever be".
pub const MAX_BROADCAST_PAYLOAD_BYTES: usize = 8 * 1024;

/// Default JWT TTL (seconds) for API-key–minted tokens in the daemon and coder.
/// Matches `livekit_api::access_token::DEFAULT_TTL` so sessions are not cut short by JWT expiry
/// under normal use (no application-level reconnect loop).
pub const DEFAULT_LIVEKIT_JWT_TTL_SECS: u64 = 6 * 60 * 60;
