//! A sink a session's notifications are raised onto.

/// A sink a session's notifications are raised onto, generic over the notification it delivers.
///
/// Generic rather than naming the kernel's `SessionNotification`: the notification type belongs to
/// `tddy-daemon-kernel`, and an interface may not depend on an implementation. A caller monomorphises
/// the port at the type it publishes — `Arc<dyn NotificationPublisher<SessionNotification>>` — and
/// the wiring links the implementation beside it, so the types unify.
///
/// Publishing never fails the RPC that raised the event: a delivery error is logged by the
/// implementation and swallowed (PRD NFR3 of `docs/ft/daemon/session-notifications.md`).
#[async_trait::async_trait]
pub trait NotificationPublisher<N: Send + Sync + 'static>: Send + Sync {
    /// Raise `notification` onto the sink. Every subscriber that wants it is offered it, in
    /// registration order.
    async fn publish(&self, notification: N);
}
