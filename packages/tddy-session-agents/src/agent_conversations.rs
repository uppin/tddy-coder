//! The conversations open with a session's roster agents, and where each one's turn loop runs.
//!
//! Moved out of `tddy-daemon`'s `connection_service` by `#unbundle` node 7 with the four handlers
//! that drive it. It holds node 5's [`SubagentSession`] rather than re-implementing one: what this
//! module owns is *which* loop a prompt reaches and when a cancel interrupts it, not how a turn is
//! taken.

use std::collections::HashMap;
use std::sync::Arc;

use crate::conversation_recorder::ConversationRecorder;
use tddy_discovery_api::api::subagent::{PermissionAnswering, SubagentSession, TurnCancelling};
use tokio::sync::{Mutex, Notify};

/// One open conversation with a roster agent.
///
/// The two variants are what the main agent must not be able to tell apart: both answer
/// `{stopReason, content}`, and only the daemon deciding where the turn loop runs sees the
/// difference.
pub enum AgentConversation {
    /// The turn loop runs here, in this process.
    Local {
        session_id: String,
        agent_id: String,
        /// Shared rather than owned by the map, so a turn can be awaited on this lock alone with
        /// the map's lock released — a turn that pinned the map would block every cancel for its
        /// whole duration, including the cancel meant to interrupt it.
        session: Arc<Mutex<Box<dyn SubagentSession>>>,
        /// Signalled when the conversation is closed. `notify_one` rather than `notify_waiters`, so
        /// a cancel that lands between the turn being spawned and its first await is still seen.
        closed: Arc<Notify>,
        /// Records the conversation's turns as they run: the transcript a replay reads, and the frames a
        /// replay tails. Opened with the session, before its first turn.
        recorder: Arc<ConversationRecorder>,
        /// The handle its parked permission requests are answered through, captured when the
        /// conversation opens. Held beside the session rather than read through it, because a turn
        /// that is waiting on a request holds the session's lock; `None` when the session parks none.
        answering: Option<Arc<dyn PermissionAnswering>>,
        /// The handle its running turn is cancelled through while the conversation stays open,
        /// captured when it opens for the reason `answering` is. `None` when a turn cannot be
        /// cancelled on its own, and a cancel closes the conversation.
        cancelling: Option<Arc<dyn TurnCancelling>>,
    },
    /// The turn loop runs on `daemon_instance_id`; this daemon forwards to it.
    Remote {
        session_id: String,
        agent_id: String,
        daemon_instance_id: String,
    },
}

impl AgentConversation {
    /// The roster agent this conversation is with, whichever daemon runs its loop.
    #[must_use]
    pub fn agent_id(&self) -> &str {
        match self {
            AgentConversation::Local { agent_id, .. }
            | AgentConversation::Remote { agent_id, .. } => agent_id,
        }
    }

    /// The session this conversation is open on, whichever daemon runs its loop.
    #[must_use]
    pub fn session_id(&self) -> &str {
        match self {
            AgentConversation::Local { session_id, .. }
            | AgentConversation::Remote { session_id, .. } => session_id,
        }
    }

    /// Whether this conversation is with `agent_id` on `session_id`, whichever daemon runs its
    /// loop.
    #[must_use]
    pub fn is_with(&self, session_id: &str, agent_id: &str) -> bool {
        let (open_session, open_agent) = match self {
            AgentConversation::Local {
                session_id,
                agent_id,
                ..
            }
            | AgentConversation::Remote {
                session_id,
                agent_id,
                ..
            } => (session_id, agent_id),
        };
        open_session == session_id && open_agent == agent_id
    }
}

/// Where an answer to one of a conversation's permission requests is delivered.
pub enum AnswerRoute {
    /// The turn loop runs here. `None` when the session parks no permission requests.
    Local(Option<Arc<dyn PermissionAnswering>>),
    /// The turn loop runs on the named daemon, which holds the request and decides the answer.
    Remote(String),
}

/// What one open conversation hands a prompt, taken out of the map so the map's lock can be
/// released before the turn is awaited.
pub enum PromptRouting {
    Local {
        session: Arc<Mutex<Box<dyn SubagentSession>>>,
        closed: Arc<Notify>,
        recorder: Arc<ConversationRecorder>,
        /// The handle the conversation's parked permission requests are answered through, `None` when
        /// the session parks none. Carried here so a permission answer can reach a request while a turn
        /// holds the session, without taking the map's lock again.
        answering: Option<Arc<dyn PermissionAnswering>>,
    },
    Remote(String),
}

/// What closing a roster agent's conversations left for its caller to finish.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ClosedConversations {
    /// The conversations whose turn loops ran here, now closed.
    pub local: Vec<String>,
    /// The `(owning daemon, conversation id)` pairs whose loops run on another daemon, to cancel there.
    pub remote: Vec<(String, String)>,
}

/// The turn loop of a local conversation a close interrupted — held so the close can tell when the
/// interrupted turn has stopped (docs/ft/daemon/session-liveness.md § Closing a session).
#[derive(Clone)]
pub struct ClosedTurnLoop {
    session: Arc<Mutex<Box<dyn SubagentSession>>>,
}

impl ClosedTurnLoop {
    /// Whether a turn still runs in it: a turn holds the conversation's session for its whole
    /// length, so one still holding it has not yet stopped at the interrupt.
    #[must_use]
    pub fn turn_still_runs(&self) -> bool {
        self.session.try_lock().is_err()
    }
}

/// How a cancel of only a conversation's running turn reaches it (see
/// [`OpenAgentConversations::turn_cancel_route`]).
pub enum TurnCancelRoute {
    /// The turn runs here and can be cancelled on its own: the conversation stays open.
    Local {
        cancelling: Arc<dyn TurnCancelling>,
        recorder: Arc<ConversationRecorder>,
        answering: Option<Arc<dyn PermissionAnswering>>,
    },
    /// The turn runs here and cannot be cancelled on its own (a model loop): the cancel closes the
    /// conversation.
    Close,
    /// The turn runs on the named daemon: the cancel is forwarded to it, and it says whether it kept the
    /// conversation.
    Remote(String),
}

/// Every conversation open on this host, keyed by conversation id.
///
/// One map for the whole host rather than one per session: a conversation id is what a caller names
/// in a prompt and a cancel, and the request carries the session it belongs to only so the status
/// can be recorded against the right roster.
#[derive(Default)]
pub struct OpenAgentConversations {
    open: Mutex<HashMap<String, AgentConversation>>,
}

impl OpenAgentConversations {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Remember one conversation under `conversation_id`.
    pub async fn insert(&self, conversation_id: String, conversation: AgentConversation) {
        self.open.lock().await.insert(conversation_id, conversation);
    }

    /// What a prompt to `conversation_id` reaches, with the agent it is with.
    ///
    /// The routing and the agent id come out together, under one lock, and the guard is dropped
    /// before anything is awaited on them: the request names a conversation, not an agent, and the
    /// status is recorded per agent.
    pub async fn routing_for(&self, conversation_id: &str) -> Option<(PromptRouting, String)> {
        let open = self.open.lock().await;
        match open.get(conversation_id)? {
            AgentConversation::Local {
                session,
                closed,
                recorder,
                answering,
                agent_id,
                ..
            } => Some((
                PromptRouting::Local {
                    session: Arc::clone(session),
                    closed: Arc::clone(closed),
                    recorder: Arc::clone(recorder),
                    answering: answering.clone(),
                },
                agent_id.clone(),
            )),
            AgentConversation::Remote {
                daemon_instance_id,
                agent_id,
                ..
            } => Some((
                PromptRouting::Remote(daemon_instance_id.clone()),
                agent_id.clone(),
            )),
        }
    }

    /// Where an answer to a permission request on `conversation_id` is delivered, when it is a
    /// conversation open on `session_id`. `None` when it is not open on that session: the map is
    /// host-wide, so a conversation another session opened is not one this session may act on.
    ///
    /// Takes only the map's lock, never a session's, so a local answer reaches a turn that is
    /// waiting on it.
    pub async fn answer_route_for(
        &self,
        session_id: &str,
        conversation_id: &str,
    ) -> Option<AnswerRoute> {
        let open = self.open.lock().await;
        let conversation = open.get(conversation_id)?;
        if conversation.session_id() != session_id {
            return None;
        }
        Some(match conversation {
            AgentConversation::Local { answering, .. } => AnswerRoute::Local(answering.clone()),
            AgentConversation::Remote {
                daemon_instance_id, ..
            } => AnswerRoute::Remote(daemon_instance_id.clone()),
        })
    }

    /// Whether a conversation is open under `conversation_id`, on any session.
    pub async fn contains(&self, conversation_id: &str) -> bool {
        self.open.lock().await.contains_key(conversation_id)
    }

    /// Forget `conversation_id`, handing back what was open under it.
    pub async fn remove(&self, conversation_id: &str) -> Option<AgentConversation> {
        self.open.lock().await.remove(conversation_id)
    }

    /// Forget `conversation_id` when it is open on `session_id`, handing back what was open under
    /// it. `None`, and nothing removed, when it is open on another session: the map is host-wide, and
    /// a caller authenticated for one session may not close another's conversation by naming it.
    pub async fn remove_on(
        &self,
        session_id: &str,
        conversation_id: &str,
    ) -> Option<AgentConversation> {
        let mut open = self.open.lock().await;
        if open.get(conversation_id)?.session_id() != session_id {
            return None;
        }
        open.remove(conversation_id)
    }

    /// How a cancel of only the running turn of `conversation_id` reaches it, when it is open on
    /// `session_id`. Takes only the map's lock, never a session's, so it reaches a turn that holds
    /// the session.
    pub async fn turn_cancel_route(
        &self,
        session_id: &str,
        conversation_id: &str,
    ) -> Option<TurnCancelRoute> {
        let open = self.open.lock().await;
        let conversation = open.get(conversation_id)?;
        if conversation.session_id() != session_id {
            return None;
        }
        Some(match conversation {
            AgentConversation::Local {
                cancelling: Some(cancelling),
                recorder,
                answering,
                ..
            } => TurnCancelRoute::Local {
                cancelling: Arc::clone(cancelling),
                recorder: Arc::clone(recorder),
                answering: answering.clone(),
            },
            AgentConversation::Local {
                cancelling: None, ..
            } => TurnCancelRoute::Close,
            AgentConversation::Remote {
                daemon_instance_id, ..
            } => TurnCancelRoute::Remote(daemon_instance_id.clone()),
        })
    }

    /// Forget every conversation with `agent_id` on `session_id`, interrupting the local ones and
    /// reporting the remote ones so their owning daemon can be told too.
    ///
    /// An in-flight local turn is interrupted rather than left to finish: the caller is the main
    /// agent, and a truncated answer accepted as whole is the failure that reaches the operator as
    /// a wrong review. A conversation whose loop runs on another daemon has to be cancelled
    /// *there* as well — dropping the routing record alone would leave that daemon's turn loop
    /// running against a clone the detach is about to delete, with nothing left on this side able
    /// to name it.
    ///
    /// Returns the conversations that were closed here, and the `(owning daemon, conversation id)`
    /// pairs the caller still has to cancel remotely, because delivering them needs the common room
    /// and this map has no transport.
    pub async fn close_every_conversation_with(
        &self,
        session_id: &str,
        agent_id: &str,
    ) -> ClosedConversations {
        self.close_every_conversation_where(|conversation| {
            conversation.is_with(session_id, agent_id)
        })
        .await
        .0
    }

    /// Every conversation open on `session_id` — `(conversation id, agent id)`, by conversation id —
    /// whichever daemon runs its loop.
    pub async fn conversations_of(&self, session_id: &str) -> Vec<(String, String)> {
        let mut found: Vec<(String, String)> = self
            .open
            .lock()
            .await
            .iter()
            .filter(|(_, conversation)| conversation.session_id() == session_id)
            .map(|(conversation_id, conversation)| {
                (conversation_id.clone(), conversation.agent_id().to_string())
            })
            .collect();
        found.sort();
        found
    }

    /// Forget every conversation open on `session_id`, with any agent, interrupting the local ones
    /// and reporting the remote ones for their owning daemon to be told — what closing the session
    /// does ([`Self::close_every_conversation_with`], for the whole session).
    ///
    /// Also answers the turn loop of each local conversation it interrupted, by conversation id, for
    /// a caller that must know when each interrupted turn has stopped — a close, before it removes
    /// the worktrees those turns write in.
    pub async fn close_every_conversation_of(
        &self,
        session_id: &str,
    ) -> (ClosedConversations, Vec<(String, ClosedTurnLoop)>) {
        self.close_every_conversation_where(|conversation| conversation.session_id() == session_id)
            .await
    }

    async fn close_every_conversation_where(
        &self,
        closes: impl Fn(&AgentConversation) -> bool,
    ) -> (ClosedConversations, Vec<(String, ClosedTurnLoop)>) {
        let mut closed = ClosedConversations::default();
        let mut loops = Vec::new();
        let mut open = self.open.lock().await;
        open.retain(|conversation_id, conversation| {
            if !closes(conversation) {
                return true;
            }
            match conversation {
                AgentConversation::Local {
                    closed: stop,
                    session,
                    ..
                } => {
                    stop.notify_one();
                    closed.local.push(conversation_id.clone());
                    loops.push((
                        conversation_id.clone(),
                        ClosedTurnLoop {
                            session: Arc::clone(session),
                        },
                    ));
                }
                AgentConversation::Remote {
                    daemon_instance_id, ..
                } => closed
                    .remote
                    .push((daemon_instance_id.clone(), conversation_id.clone())),
            }
            false
        });
        closed.local.sort();
        closed.remote.sort();
        (closed, loops)
    }
}
