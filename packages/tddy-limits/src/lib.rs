//! Named, visible limits for the daemon's bounded resources, and the shared backoff policy.
//!
//! A bounded resource — a queue, a worker pool, a map of pending calls, a breaker — registers a
//! [`LimitSpec`] with a [`LimitRegistry`] and keeps the [`LimitHandle`] it gets back. The handle
//! reports depth, rejections and drops; the registry's [`LimitRegistry::readings`] is what the
//! daemon's `/metrics` endpoint and its metrics store sample. Dropping the last clone of a handle
//! removes the limit, so a resource that goes away stops being reported.
//!
//! Production code registers into [`LimitRegistry::process`]; tests build their own
//! [`LimitRegistry::new`] so parallel tests never see each other's limits.

mod backoff;
mod registry;

pub use backoff::Backoff;
pub use registry::{InFlight, LimitHandle, LimitKind, LimitReading, LimitRegistry, LimitSpec};
