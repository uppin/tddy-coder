//! How a listed session's orchestration mark and liveness are spelled on the wire.

pub(crate) fn orchestration_mark_proto(
    mark: tddy_core::OrchestrationMark,
) -> tddy_service_interface::proto::session::OrchestrationMark {
    tddy_service_interface::proto::session::OrchestrationMark {
        mark: mark.mark.as_str().to_string(),
        note: mark.note.unwrap_or_default(),
        set_by_session_id: mark.set_by_session_id,
        at_unix_ms: mark.at_unix_ms,
    }
}

/// `liveness` as `SessionEntry` carries it (`#live-truth` 3/5).
pub(crate) fn liveness_on_the_wire(
    liveness: tddy_session_activity_api::api::session_records::SessionLiveness,
) -> tddy_service_interface::proto::session::SessionLiveness {
    use tddy_service_interface::proto::session::SessionLiveness as Wire;
    use tddy_session_activity_api::api::session_records::SessionLiveness;
    match liveness {
        SessionLiveness::Live => Wire::Live,
        SessionLiveness::Unreachable => Wire::Unreachable,
        SessionLiveness::WasLive => Wire::WasLive,
        SessionLiveness::Stopped => Wire::Stopped,
    }
}
