use tddy_core::tab_roster::{LaunchNode, TMUX_KIND};

/// The tmux session a tab's chain records wrapping its agent, and where it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::connection_service::svc_terminal_ports) enum WrappingTmux {
    /// On this host, run as `os_user`.
    Here { name: String, os_user: String },
    /// On the session's target.
    OnTarget { name: String },
}

/// The tmux session `launch` records wrapping an agent (its `tmux` node), here or — for a chain
/// that starts `target` — on the session's target. `None` for a chain with no `tmux` node, or a
/// node that does not name its session (and, here, its user).
pub(in crate::connection_service::svc_terminal_ports) fn wrapping_tmux(
    launch: &[LaunchNode],
) -> Option<WrappingTmux> {
    let wrapper = launch.iter().find(|node| node.kind == TMUX_KIND)?;
    let name = wrapper
        .property(tddy_core::tab_roster::SESSION_PROPERTY)?
        .to_string();
    if launch.first().map(|node| node.kind.as_str()) == Some(tddy_core::tab_roster::TARGET_KIND) {
        return Some(WrappingTmux::OnTarget { name });
    }
    let os_user = wrapper
        .property(tddy_core::tab_roster::OS_USER_PROPERTY)?
        .to_string();
    Some(WrappingTmux::Here { name, os_user })
}
