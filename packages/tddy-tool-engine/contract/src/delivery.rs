//! How an orchestrator best reaches one of its sessions, as `ListProjectSessions` reports it.

use serde::{Deserialize, Serialize};

/// One session's best route.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DeliveryRoute {
    Native { peer_name: String },
    Terminal,
    Inbox,
}
