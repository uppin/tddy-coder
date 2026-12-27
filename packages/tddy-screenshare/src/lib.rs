pub mod bridge;
pub mod client;
pub mod common;
pub mod inspect;
pub mod streamer;

pub use api::{
    char_to_keysym, read_inspect_report, read_readiness, write_inspect_report, write_readiness,
    AdvertisedMethod, AuthenticationRefused, BridgeReadiness, ConnectTarget, Credentials,
    FailureKind, InspectReport, InspectTarget, ScreenSharingClient, INSPECT_FLAG,
};
pub use bridge::{run_bridge, BridgeConfig};
pub use inspect::{run_inspect, BridgeMode};

// The interface: the `tddy_screenshare_api` crate, built from the `api/` directory beside this
// file. The implementation depends on it and re-exports it, so the root names stay for existing
// wiring callers.
pub use tddy_screenshare_api::api;
