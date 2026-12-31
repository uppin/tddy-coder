//! What other modules may know of automations: what one is — its trigger and action, how it is
//! asked for and changed, and its bounds — and the ports a host keeps and runs them through.
//! `tddy-automations` keeps and runs them.

pub mod error;
pub mod host_automations;
pub mod limits;
pub mod model;
pub mod ports;
mod summary;
