//! The coder's room participant over LiveKit: [`LiveKitParticipantHost`] implements
//! `tddy-coder`'s `SessionParticipantHost` port, so the coder library never names LiveKit.
//! [`build_executor`] registers the relayed build/build-list toolcalls' executor, over the
//! build engine this binary's wiring runs. [`wire_engines`] builds the engines a run is handed, for
//! this binary and `tddy-demo`. [`ServiceSurfaces`] builds the services a run answers with on each
//! transport, the coder's terminals among them ([`session_terminals`]). [`TerminalLocalTui`] is the
//! UI a run draws in its own terminal. [`wire_git`] builds the git and the recipes a run works with.
//! [`wire_agent_files`] builds what reads a run's coding-agent files.

pub mod build_executor;
pub mod engines;
pub mod livekit_participant_host;
pub mod local_tui;
pub mod rpc_surfaces;
pub mod session_terminals;

pub use engines::{wire_agent_files, wire_engines, wire_git};
pub use livekit_participant_host::LiveKitParticipantHost;
pub use local_tui::TerminalLocalTui;
pub use rpc_surfaces::ServiceSurfaces;
