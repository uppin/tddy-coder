use tddy_agent_backend_api::api::provider_route::{RouteShape, RoutedAgent};
use tddy_coding_agent_specs_api::api::{CodingAgentSpec, RouteSlot};

use crate::spec::pass_env::admits_a_tddy_variable;

/// A `coding_agent.route` slot refused at load because its shape cannot be rendered as declared:
/// `shape: inline_config` without a `config_env` to carry the configuration in, with a
/// `config_env` matching `TDDY_*` (an agent never sees a daemon variable), or with a `files_dir`
/// (an inline route writes no file). The message names the field.
pub(crate) fn route_slot_errors(route: &RouteSlot) -> Result<(), String> {
    if route.shape != RouteShape::InlineConfig {
        return Ok(());
    }
    let Some(config_env) = route.config_env.as_deref() else {
        return Err(
            "shape `inline_config` needs a `config_env` naming the variable that carries the \
             route's configuration inline"
                .to_string(),
        );
    };
    if admits_a_tddy_variable(config_env) {
        return Err(format!(
            "config_env '{config_env}' would hand the route's configuration over in a TDDY_* \
             variable, which no agent sees"
        ));
    }
    if route.files_dir.is_some() {
        return Err(
            "shape `inline_config` takes no `files_dir`: an inline route writes no file"
                .to_string(),
        );
    }
    Ok(())
}

/// What a route body knows of `spec` (`#agent-tools 13/19`): its id, its product, its route
/// support, its `route.key_env` and its `route.config_env`. A spec without a `route` section gives an agent with no
/// providers, which every route body refuses.
pub fn routed_agent(spec: &CodingAgentSpec) -> RoutedAgent {
    RoutedAgent {
        id: spec.id.clone(),
        product: spec.product().to_string(),
        support: spec.route_support(),
        key_env: spec
            .agent
            .route
            .as_ref()
            .and_then(|route| route.key_env.clone()),
        config_env: spec
            .agent
            .route
            .as_ref()
            .and_then(|route| route.config_env.clone()),
    }
}
