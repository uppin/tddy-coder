//! The coder's room participant over LiveKit: [`LiveKitParticipantHost`] implements
//! `tddy-coder`'s `SessionParticipantHost` port, so the coder library never names LiveKit.
//! [`build_executor`] registers the relayed build/build-list toolcalls' executor, over the
//! build engine this binary's wiring runs.

pub mod build_executor;
pub mod livekit_participant_host;

pub use livekit_participant_host::LiveKitParticipantHost;
