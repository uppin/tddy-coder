//! The bounds an automation is held to.

/// The most automations one project keeps on one host.
pub const MAX_AUTOMATIONS_PER_PROJECT: usize = 32;
/// The shortest interval trigger: a minute.
pub const MIN_INTERVAL_SECS: u64 = 60;
/// The longest interval trigger: a week.
pub const MAX_INTERVAL_SECS: u64 = 604_800;
/// The longest text a delivery action carries, in bytes.
pub const MAX_TEXT_BYTES: usize = 8_192;
