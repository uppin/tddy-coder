//! tddy-rdp — RDP-to-LiveKit bridge library.
//!
//! Provides `RdpClient`, which implements `ScreenSharingClient` using the IronRDP library.
//! The `tddy-rdp` binary in `whole/` wires it into `run_bridge`.

#![allow(unexpected_cfgs)]

#[cfg(not(tddy_bazel_api))]
pub(crate) use tddy_screenshare::api as screenshare_api;
#[cfg(tddy_bazel_api)]
pub(crate) use tddy_screenshare_api::api as screenshare_api;

pub mod rdp_client;
