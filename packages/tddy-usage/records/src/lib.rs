//! The codecs of the two files a session keeps for usage accounting: the context its launch records
//! ([`USAGE_CONTEXT_FILE`]) and the conversations it opened besides its main one
//! ([`CONVERSATION_REGISTRY_FILE`]), each read and written through the filesystem port.

mod context_file;
mod registry;

pub use context_file::{
    read_usage_context_on, write_usage_context_on, UsageContextFile, USAGE_CONTEXT_FILE,
};
pub use registry::{
    register_conversation_on, registered_conversations_on, RegisteredConversation,
    CONVERSATION_REGISTRY_FILE,
};
