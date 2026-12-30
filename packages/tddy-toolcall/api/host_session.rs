//! The address of the daemon-hosted service a session relays its host requests to.

/// RPC service name a tddy-coder session addresses to relay `spawn_conversation` back to the daemon
/// over its **stdio** pipe (the daemon hosts this service; the coder is the client). Shared here so
/// the daemon-hosted service and the coder-side relay client agree on the address without either
/// crate depending on the other.
pub const HOST_SESSION_SERVICE: &str = "tddy.host.HostSessionService";
/// Unary method on [`HOST_SESSION_SERVICE`]: spawn a new conversation for the calling session.
pub const SPAWN_CONVERSATION_METHOD: &str = "SpawnConversation";
/// Unary method on [`HOST_SESSION_SERVICE`]: start a conversation of any session type from
/// `StartSession`'s arguments, answering with the start's handle.
pub const START_CONVERSATION_METHOD: &str = "StartConversation";
/// Unary method on [`HOST_SESSION_SERVICE`]: the start ledger's record of a conversation's start.
pub const CONVERSATION_START_STATUS_METHOD: &str = "ConversationStartStatus";
/// Unary method on [`HOST_SESSION_SERVICE`]: cancel a conversation's start.
pub const CONVERSATION_START_CANCEL_METHOD: &str = "ConversationStartCancel";
/// Unary method on [`HOST_SESSION_SERVICE`]: the GitHub token of the account the **named** session's
/// project acts as. Like every request on that service it carries the caller's `session_id`, because
/// the socket it arrives on serves every tool session of one OS user.
pub const GITHUB_TOKEN_METHOD: &str = "GithubToken";
/// Unary method on [`HOST_SESSION_SERVICE`]: make the key for a destination usable for the
/// **named** session's agent, by asking its owner to unlock it (`#key-unlock` 4/7). Like every
/// request on that service it carries the caller's `session_id`, because the socket it arrives on
/// serves every tool session of one OS user.
pub const SSH_KEY_METHOD: &str = "SshKey";
