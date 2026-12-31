//! The interface of the index daemon: `code_index.CodeIndexService` as generated code, the
//! coordinate it is served at, and the port that says which worktrees the index serves.
//!
//! `tddy-index-daemon` implements it; a caller of the index depends on this crate alone.

use std::path::Path;

use tokio_stream::wrappers::ReceiverStream;

pub mod proto {
    /// The canonical message types, the `tddy-rpc` service trait and server, and the tonic adapter
    /// that delegates one implementation of that trait to the gRPC server trait below.
    pub mod code_index {
        include!(concat!(env!("OUT_DIR"), "/code_index.rs"));
    }

    /// The tonic gRPC server and client, over the same message types via `extern_path`.
    pub mod tonic_code_index {
        #![allow(unused_imports, clippy::all)]
        include!(concat!(env!("OUT_DIR"), "/tonic_code_index/code_index.rs"));
    }
}

/// The coordinate a client addresses this service at.
///
/// It lives in this crate rather than in `tddy-service` because this crate owns
/// `code_index.proto` and is a dependency of every caller that addresses it — the rule
/// `tddy-terminal-rpc` states for `TERMINAL_SESSION_SERVICE`. Only coordinates whose served and
/// addressed ends sit in different crates belong in the shared catalog.
pub const CODE_INDEX_SERVICE: &str = "code_index.CodeIndexService";

/// The proto's file-descriptor set, so a host can merge this service into gRPC reflection without
/// re-parsing the schema.
pub static CODE_INDEX_DESCRIPTOR_BYTES: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/code_index_descriptors.bin"));

/// A stream of events a running operation reports as it goes.
///
/// A channel rather than a materialised list, because the point of streaming these operations is
/// that the caller hears about a seven-minute index while it is happening. It is also the
/// back-channel that tells the service its caller has gone: a send into a dropped receiver fails,
/// and that failure is the only disconnect signal a handler gets.
pub type EventStream<T> = ReceiverStream<Result<T, tddy_rpc::Status>>;

/// Which worktrees the host's code index serves.
pub trait IndexedWorkspaces: Send + Sync {
    /// Whether the index can serve `root`.
    fn serves(&self, root: &Path) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publishes_the_coordinate_its_schema_declares() {
        // Given this crate's proto as it sits on disk
        let schema = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("proto/code_index.proto"),
        )
        .expect("the proto this crate owns");
        let package = declared(&schema, "package ").expect("a package declaration");
        let service = declared(&schema, "service ").expect("a service declaration");

        // Then the published coordinate is the one the schema declares
        assert_eq!(format!("{package}.{service}"), CODE_INDEX_SERVICE);
    }

    /// The first identifier following `keyword` at the start of a line, stripped of its terminator.
    fn declared(schema: &str, keyword: &str) -> Option<String> {
        schema
            .lines()
            .find_map(|line| line.trim().strip_prefix(keyword))
            .map(|rest| {
                rest.trim()
                    .trim_end_matches(&[';', '{'][..])
                    .trim()
                    .to_string()
            })
    }
}
