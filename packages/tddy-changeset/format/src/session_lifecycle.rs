//! The unified session directory's path layout: the canonical on-disk path
//! (`{base}/sessions/{id}/`), the session-id segment rule, and the effective session id a
//! resume resolves — all pure, no I/O. The directory's creators and the bootstrap they serve
//! stay in `tddy-changeset`, which re-exports this module at its old path.
//!
//! PRD: one UUID v7 per process, one `sessions/<id>/` tree.

use std::path::{Path, PathBuf};

/// The `sessions/` directory the unified layout keeps every session in — the store's
/// `SESSIONS_SUBDIR` (`tddy_session_store_api::api::output`), spelled here because a library
/// may not name an interface. `tddy-changeset`'s own tests pin the two together.
const SESSIONS_SUBDIR: &str = "sessions";

/// Effective engine / filesystem session id when the backend returns a distinct agent thread id.
/// The process-bound id (allocated at startup or supplied by the spawner) always wins.
#[must_use]
pub fn resolve_effective_session_id(
    process_session_id: Option<&str>,
    backend_session_id: Option<&str>,
) -> Option<String> {
    log::debug!(
        "resolve_effective_session_id: process={:?} backend={:?}",
        process_session_id,
        backend_session_id
    );
    if let Some(pid) = process_session_id.filter(|s| !s.trim().is_empty()) {
        log::info!(
            "session id: keeping process/session id {} (ignoring backend id if different)",
            pid
        );
        return Some(pid.to_string());
    }
    backend_session_id.map(str::to_string)
}

/// Canonical on-disk path for the unified contract: `{base}/sessions/{session_id}/` (no I/O).
#[must_use]
pub fn unified_session_dir_path(session_base: &Path, session_id: &str) -> PathBuf {
    session_base.join(SESSIONS_SUBDIR).join(session_id)
}

/// Reason a `session_id` cannot be used as a single path segment under `sessions/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionIdValidationError {
    Empty,
    TooLong,
    NotSingleSegment,
    InvalidDot,
    InvalidCharacter,
}

impl SessionIdValidationError {
    /// Message suitable for gRPC `INVALID_ARGUMENT` and CLI errors.
    #[must_use]
    pub const fn message(&self) -> &'static str {
        match self {
            Self::Empty => "session_id is required",
            Self::TooLong => "session_id is too long",
            Self::NotSingleSegment => "session_id must be a single path segment",
            Self::InvalidDot => "invalid session_id",
            Self::InvalidCharacter => "session_id contains invalid characters",
        }
    }
}

/// Ensures `session_id` is safe to join under `{base}/sessions/` (no `..`, separators, or odd characters).
pub fn validate_session_id_segment(session_id: &str) -> Result<(), SessionIdValidationError> {
    let s = session_id.trim();
    if s.is_empty() {
        return Err(SessionIdValidationError::Empty);
    }
    if s.len() > 512 {
        return Err(SessionIdValidationError::TooLong);
    }
    if s.contains('/') || s.contains('\\') || s.contains('\0') {
        return Err(SessionIdValidationError::NotSingleSegment);
    }
    if s == "." || s == ".." {
        return Err(SessionIdValidationError::InvalidDot);
    }
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            continue;
        }
        return Err(SessionIdValidationError::InvalidCharacter);
    }
    Ok(())
}

