//! The definitions an agent's tool server is given cover what the daemon offers and what the queue
//! predicates name.

use std::collections::HashSet;

use tddy_tool_engine::agent_tool_defs::agent_tool_defs;
use tddy_tool_engine::project_home_tools::project_home_offered_catalog;
use tddy_tool_engine::tool_catalog;
use tddy_tool_engine_contract::ToolDef;
use tddy_tool_engine_session_tools::work_item_git_tools::is_stack_git_tool;
use tddy_tool_engine_session_tools::work_queue_tools::is_stack_tool;

fn names(defs: &[ToolDef]) -> Vec<&str> {
    defs.iter().map(|def| def.name.as_str()).collect()
}

#[test]
fn every_tool_a_project_home_session_is_offered_can_be_registered() {
    // Given what an agent's server can register: the static catalog and the given definitions
    let given = agent_tool_defs();
    let catalog = tool_catalog();
    let registrable: HashSet<&str> = [
        &catalog,
        &given.work_queue,
        &given.work_group_session,
        &given.session,
    ]
    .into_iter()
    .flat_map(|defs| names(defs))
    .collect();

    // When each tool a project-home session is offered is looked for among them
    let offered = project_home_offered_catalog();
    let unknown: Vec<&str> = names(&offered)
        .into_iter()
        .filter(|name| !registrable.contains(name))
        .collect();

    // Then none is unknown to the agent's server
    assert_eq!(unknown, Vec::<&str>::new());
}

#[test]
fn the_work_queue_group_holds_exactly_the_tools_the_queue_predicates_name() {
    // Given the given definitions
    let given = agent_tool_defs();
    let is_queue_tool = |name: &str| is_stack_tool(name) || is_stack_git_tool(name);

    // When each group is held against the predicates
    let unnamed_queue_tools: Vec<&str> = names(&given.work_queue)
        .into_iter()
        .filter(|name| !is_queue_tool(name))
        .collect();
    let queue_tools_elsewhere: Vec<&str> = names(&given.work_group_session)
        .into_iter()
        .chain(names(&given.session))
        .filter(|name| is_queue_tool(name))
        .collect();

    // Then the work-queue group is the predicates' own set
    assert_eq!(unnamed_queue_tools, Vec::<&str>::new());
    assert_eq!(queue_tools_elsewhere, Vec::<&str>::new());
}

#[test]
fn no_tool_is_given_twice() {
    // Given every given definition
    let given = agent_tool_defs();
    let all: Vec<&str> = [&given.work_queue, &given.work_group_session, &given.session]
        .into_iter()
        .flat_map(|defs| names(defs))
        .collect();

    // When the names seen before are collected
    let mut seen = HashSet::new();
    let repeated: Vec<&str> = all.into_iter().filter(|name| !seen.insert(*name)).collect();

    // Then there is none
    assert_eq!(repeated, Vec::<&str>::new());
}
