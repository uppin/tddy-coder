//! The interface of `tddy-terminal-rpc`: the control-lease values, the terminal kind strings, the
//! tmux session value, the snapshot-and-subscribe rule and the relay configuration. It serves
//! nothing and opens nothing: the bridge, the service and the relay are the implementation's.

mod control;
mod kinds;
mod relay;
mod snapshot;
mod tmux;

pub use control::{ControlChange, ControlClaim};
pub use kinds::{
    SANDBOX_WRAPPER_KIND, TARGET_WRAPPER_KIND, TMUX_KIND, TMUX_NEW_KIND, TMUX_WRAPPER_KIND,
};
pub use relay::PtyRelayConfig;
pub use snapshot::{snapshot_and_subscribe, unsized_screen_refusal};
pub use tmux::TmuxSession;
