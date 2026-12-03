//! Whether a shell's connection carries the caller's ssh agent to the target (`#target-key` 1/3).
//!
//! Off unless asked for. A forwarded agent lives only as long as the one connection that carries
//! it: a tmux session on the target outlives it, and the agent's git over SSH fails from then on.
//! So a session asks for forwarding explicitly, knowing its git then needs this machine awake, and
//! every other session uses the target's own agent instead.

/// Whether a shell forwards the caller's ssh agent to its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AgentForwarding {
    /// The target sees none of the caller's agent: OpenSSH runs with `ForwardAgent=no`, whatever
    /// the caller's `~/.ssh/config` says, and Coder without `--forward-agent`.
    #[default]
    Off,
    /// The caller's agent is forwarded for the connection's lifetime.
    On,
}

impl AgentForwarding {
    /// `On` for `true`, `Off` for `false` — a session record's flag as a forwarding choice.
    pub fn from_flag(forward: bool) -> Self {
        if forward {
            Self::On
        } else {
            Self::Off
        }
    }

    /// Whether the agent is forwarded.
    pub fn is_on(self) -> bool {
        self == Self::On
    }
}
