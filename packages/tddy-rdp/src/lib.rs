//! tddy-rdp — RDP-to-LiveKit bridge library.
//!
//! Provides `RdpClient`, which implements `ScreenSharingClient` using the IronRDP library.
//! The `tddy-rdp` binary in `whole/` wires it into `run_bridge`.

pub(crate) use tddy_screenshare_api::api as screenshare_api;

pub mod rdp_client;
