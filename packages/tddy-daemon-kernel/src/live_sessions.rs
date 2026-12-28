//! The kernel's holders of the [`HeldSessions`] port: a daemon that holds no processes, and one
//! whose holder does not exist yet. The port and the [`LiveSessions`] value it answers live in the
//! kernel's interface (`tddy-daemon-kernel/api`); the implementations stay here, beside the
//! managers that produce the snapshots.

pub use tddy_daemon_kernel_api::api::{HeldSessions, LiveSessions};

/// A daemon that holds no processes: nothing is live and there is nothing to stop. What a surface
/// built without the daemon's managers (every test fixture) is given.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoHeldSessions;

#[async_trait::async_trait]
impl HeldSessions for NoHeldSessions {
    async fn live_sessions(&self) -> LiveSessions {
        LiveSessions::none()
    }

    async fn stop_session(&self, _session_id: &str) {}
}

/// A [`HeldSessions`] whose holder does not exist yet: a surface built before the daemon's session
/// host (Telegram, the remote-git service) is handed this, and the host is bound once it is built.
/// Until then nothing is live and there is nothing to stop — the same answer as [`NoHeldSessions`].
#[derive(Default)]
pub struct LateBoundHeldSessions {
    bound: std::sync::OnceLock<std::sync::Arc<dyn HeldSessions>>,
}

impl LateBoundHeldSessions {
    pub fn new() -> Self {
        Self::default()
    }

    /// Bind the real holder. The first binding wins; a later one is ignored.
    pub fn bind(&self, holder: std::sync::Arc<dyn HeldSessions>) {
        let _ = self.bound.set(holder);
    }
}

#[async_trait::async_trait]
impl HeldSessions for LateBoundHeldSessions {
    async fn live_sessions(&self) -> LiveSessions {
        match self.bound.get() {
            Some(holder) => holder.live_sessions().await,
            None => LiveSessions::none(),
        }
    }

    async fn stop_session(&self, session_id: &str) {
        if let Some(holder) = self.bound.get() {
            holder.stop_session(session_id).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Holding(&'static str);

    #[async_trait::async_trait]
    impl HeldSessions for Holding {
        async fn live_sessions(&self) -> LiveSessions {
            LiveSessions::of([self.0])
        }
        async fn stop_session(&self, _session_id: &str) {}
    }

    #[tokio::test]
    async fn a_late_bound_holder_reports_nothing_live_until_it_is_bound() {
        // Given
        let late = LateBoundHeldSessions::new();
        let before = late.live_sessions().await;

        // When
        late.bind(std::sync::Arc::new(Holding("jailed")));
        let after = late.live_sessions().await;

        // Then
        assert_eq!(
            (before, after),
            (LiveSessions::none(), LiveSessions::of(["jailed"]))
        );
    }

    #[test]
    fn a_fresh_daemon_holds_no_live_session() {
        // Given / When
        let live = LiveSessions::none();

        // Then
        assert!(!live.contains("any-session"));
    }

    #[test]
    fn only_the_named_sessions_are_live() {
        // Given / When
        let live = LiveSessions::of(["s-1", "s-2"]);

        // Then
        assert_eq!(
            (
                live.contains("s-1"),
                live.contains("s-2"),
                live.contains("s-3")
            ),
            (true, true, false)
        );
    }

    #[test]
    fn a_union_is_live_wherever_either_side_is() {
        // Given
        let terminals = LiveSessions::of(["pty-session"]);
        let sandboxes = LiveSessions::of(["jailed-session"]);

        // When
        let live = terminals.union(sandboxes);

        // Then
        assert_eq!(live, LiveSessions::of(["pty-session", "jailed-session"]));
    }
}

#[cfg(test)]
mod liveness_tests {
    use super::*;

    #[test]
    fn a_session_held_while_unreachable_may_be_running_but_is_not_live() {
        // Given
        let live = LiveSessions::of(["held"]).with_unreachable(["lost"]);

        // When / Then
        assert_eq!(
            (
                live.contains("lost"),
                live.is_unreachable("lost"),
                live.may_be_running("lost"),
                live.may_be_running("held"),
                live.may_be_running("gone"),
            ),
            (false, true, true, true, false)
        );
    }

    #[test]
    fn a_union_keeps_both_snapshots_unreachable_sessions() {
        // Given
        let one = LiveSessions::none().with_unreachable(["a"]);
        let other = LiveSessions::none().with_unreachable(["b"]);

        // When
        let both = one.union(other);

        // Then
        assert_eq!(
            (both.is_unreachable("a"), both.is_unreachable("b")),
            (true, true)
        );
    }
}
