//! tddy-vnc — VNC-to-LiveKit bridge library.
//!
//! Provides:
//! - `vnc_client` — RFB VNC client implementing `ScreenSharingClient`.
//! - `security` — RFB security-type parsing and sign-in method selection.
//!
//! The generic bridge loop, LiveKit streamer, and pixel helpers live in
//! `tddy-screenshare`. The `tddy-vnc` binary in `whole/` wires `VncClientState` into `run_bridge`.

#![allow(unexpected_cfgs)]

#[cfg(not(tddy_bazel_api))]
pub(crate) use tddy_screenshare::api as screenshare_api;
#[cfg(tddy_bazel_api)]
pub(crate) use tddy_screenshare_api::api as screenshare_api;

pub mod security;
pub mod vnc_client;
