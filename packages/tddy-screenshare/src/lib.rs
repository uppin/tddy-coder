#![allow(unexpected_cfgs)]

pub mod bridge;
pub mod client;
pub mod common;
pub mod inspect;
pub mod streamer;

// The interface: under Bazel the `tddy_screenshare_api` crate, under Cargo the `api/` directory
// beside this file. The implementation depends on its interface and re-exports it, so
// `tddy_screenshare::api::ScreenSharingClient` is the same type for every caller; the root names
// stay for existing wiring callers. The `cfg` names the Bazel build (`.bazelrc` sets it for
// every Rust target; Cargo never does).
#[cfg(not(tddy_bazel_api))]
#[path = "../api/mod.rs"]
pub mod api;
#[cfg(tddy_bazel_api)]
pub use tddy_screenshare_api::api;

pub use api::{
    char_to_keysym, read_inspect_report, read_readiness, write_inspect_report, write_readiness,
    AdvertisedMethod, AuthenticationRefused, BridgeReadiness, ConnectTarget, Credentials,
    FailureKind, InspectReport, InspectTarget, ScreenSharingClient, INSPECT_FLAG,
};
pub use bridge::{run_bridge, BridgeConfig};
pub use inspect::{run_inspect, BridgeMode};
