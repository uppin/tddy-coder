//! The wire form of item state sent to the daemon that holds a queue (`#queue-truth` 4/12): the
//! call, its answer and their codec are the changeset format crate's
//! ([`tddy_changeset_format::queue_sync_wire`]), re-exported here; what this crate adds is how a
//! signal write becomes one of the call's writes and back.

pub use tddy_changeset_format::queue_sync_wire::*;

use crate::item_signals::{SignalValue, SignalWrite};

impl From<&SignalWrite> for SignalWriteCall {
    fn from(write: &SignalWrite) -> Self {
        Self {
            key: write.key.clone(),
            value: write.value.as_ref().map(|value| SignalValueCall {
                text: value.text.clone(),
                tone: value.tone,
            }),
        }
    }
}

impl From<SignalWriteCall> for SignalWrite {
    fn from(call: SignalWriteCall) -> Self {
        Self {
            key: call.key,
            value: call.value.map(|value| SignalValue {
                text: value.text,
                tone: value.tone,
            }),
        }
    }
}
