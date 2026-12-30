//! The messages of ACP's protobuf mirror (`tddy.acp.v1`): what an ACP frame is, on the wire and in a
//! session's `acp-transcript.jsonl`.
//!
//! A contract part (`docs/dev/guides/flat-dependencies.md` § Parts of a crate): a library may name these
//! types, which it could not if they lived in an interface crate. The served `AcpService` trait stays in
//! `tddy-service-interface`.

pub mod proto {
    #![allow(clippy::all)]
    include!(concat!(env!("OUT_DIR"), "/tddy.acp.v1.rs"));
}
