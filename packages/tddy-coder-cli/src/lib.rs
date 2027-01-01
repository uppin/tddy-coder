//! The coder's room participant over LiveKit: [`LiveKitParticipantHost`] implements
//! `tddy-coder`'s `SessionParticipantHost` port, so the coder library never names LiveKit.
//! [`build_executor`] registers the relayed build/build-list toolcalls' executor, over the
//! build engine this binary's wiring runs. [`wire_engines`] builds the engines a run is handed, for
//! this binary and `tddy-demo`. [`ServiceSurfaces`] builds the services a run answers with on each
//! transport. [`TerminalLocalTui`] is the UI a run draws in its own terminal.

pub mod build_executor;
pub mod engines;
pub mod livekit_participant_host;
pub mod local_tui;
pub mod rpc_surfaces;

pub use engines::wire_engines;
pub use livekit_participant_host::LiveKitParticipantHost;
pub use local_tui::TerminalLocalTui;
pub use rpc_surfaces::ServiceSurfaces;
