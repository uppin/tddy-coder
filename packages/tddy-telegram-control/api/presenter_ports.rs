//! The presenter operations a Telegram-started session is followed and answered through.
//!
//! The observer task and the intent client used to be named in
//! `tddy-session-activity`; they are ports here instead, implemented by `tddy-daemon`'s
//! wiring over them. The observer port is generic over the operator channel for the same
//! reason the activity interface's publisher is generic over its notification: the channel
//! type belongs to `tddy-daemon-kernel`, and an interface may not depend on an
//! implementation. A caller monomorphises the port at the channel it publishes on —
//! `Arc<dyn PresenterObserver<SharedOperatorChannel>>` — and the wiring links the
//! implementation beside it, so the types unify.

/// Starting the presenter observer of a spawned session: the task that connects to the
/// child's presenter stream and republishes its events onto the operator channel.
pub trait PresenterObserver<C>: Send + Sync {
    /// Follow `session_id`'s presenter stream on `grpc_port`, publishing onto `channel`.
    fn spawn_presenter_observer(&self, channel: C, session_id: &str, grpc_port: u16);
}

/// What an operator's chats send into a running session's presenter: feature text, document
/// decisions and elicitation answers, each delivered to the child on `grpc_port`.
#[async_trait::async_trait]
pub trait PresenterIntent: Send + Sync {
    /// Deliver feature text to the running child.
    async fn submit_feature_text(&self, grpc_port: u16, text: &str) -> anyhow::Result<()>;

    /// Approve the session's document under review.
    async fn approve_session_document(&self, grpc_port: u16) -> anyhow::Result<()>;

    /// Ask for the session's document under review to be refined.
    async fn refine_session_document(&self, grpc_port: u16) -> anyhow::Result<()>;

    /// View the session's document under review.
    async fn view_session_document(&self, grpc_port: u16) -> anyhow::Result<()>;

    /// Dismiss the document viewer.
    async fn dismiss_viewer(&self, grpc_port: u16) -> anyhow::Result<()>;

    /// Reject the session's document under review.
    async fn reject_session_document(&self, grpc_port: u16) -> anyhow::Result<()>;

    /// Answer a single-select clarification with the option at `option_index`.
    async fn answer_clarification_select(
        &self,
        grpc_port: u16,
        option_index: u32,
    ) -> anyhow::Result<()>;

    /// Answer a multi-select clarification with `indices`, or with the free-text `other`
    /// when the shortcut carries one.
    async fn answer_clarification_multi_select(
        &self,
        grpc_port: u16,
        indices: Vec<u32>,
        other: String,
    ) -> anyhow::Result<()>;

    /// Answer a clarification with free text.
    async fn answer_clarification_text(&self, grpc_port: u16, text: &str) -> anyhow::Result<()>;
}
