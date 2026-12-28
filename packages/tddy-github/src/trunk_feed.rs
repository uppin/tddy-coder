//! The trunk-feed values, traits and parsers live in the crate's interface
//! ([`tddy_github_api::api::trunk_feed`]); this path is kept so existing callers keep working. The
//! polling rule itself moved with its only user, `tddy-session-activity`'s trunk watch.

pub use tddy_github_api::api::trunk_feed::*;
