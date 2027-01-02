//! The values a program assembles a session host over.

/// What a session host is assembled over: the effects the program that builds it chooses once.
#[derive(Clone)]
pub struct HostAssembly {
    /// The sandbox's host effects, for every jail the host spawns.
    pub sandbox: tddy_sandbox_contract::ports::SandboxPorts,
    /// The git the host runs, resolved each time one is needed.
    pub git: tddy_git_exec_contract::GitResolver,
    /// The framing of every socket and pipe the host serves RPC over.
    pub framing: tddy_stdio_contract::Framing,
}
