//! `coding_agent.route.{providers, shape}` values: in the crate's interface
//! (`tddy_agent_backend_api::api::provider_route`), re-exported here at their old paths. What
//! decides a route stays in `by_spec` and `codex`, beside the route bodies that read them.

pub use tddy_agent_backend_api::api::provider_route::{
    bodies_accept, ProviderKind, RouteShape, RouteSupport, RoutedAgent,
};
