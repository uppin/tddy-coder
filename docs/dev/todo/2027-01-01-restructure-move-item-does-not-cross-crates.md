# `move_item` cannot move items into a module of another crate

**Status:** Open
**Recorded:** 2027-01-01, PR #1664 (`#flat-t4` 64b)

Cutting `tddy-session-lifecycle` from `tddy-session-files` moves a few rules, not whole modules, into the crates that
call them. No operation does that: `move_module_to_crate` takes a module, and `move_item` stays inside one crate.
`check --deep` refuses:

```json
{"op":"move_item","anchor":{"kind":"items","file":"packages/tddy-session-files/src/context_files.rs",
  "items":["tddy_session_files::context_files::SHARED_CONTEXT_GLOBS","tddy_session_files::context_files::context_globs"]},
 "to":"tddy_workflow::session_type","reexport":"none"}
```

```
tddy-tools: the index daemon refused this run (InvalidArgument): plan is malformed: `tddy_workflow::session_type`
is in `tddy_workflow`, and the anchor is in `tddy_session_files`: `move_item` stays inside one crate
```

The same words refused the three other moves, all moved by hand:

```rust
// tddy-session-files/src/context_files.rs
enum SessionContextAgent { .. }  fn context_agent_for_session(..)   // -> tddy-session-lifecycle, svc_resolve_os_user
// tddy-session-files/src/session_attachment_staging.rs
fn default_staging_base_dir() -> PathBuf                            // -> tddy-session-lifecycle, svc_host_builders
// tddy-session-files/src/stack_doc_attachments.rs
fn is_node_changeset(..)  fn attached_changeset_prompt_line(..)  fn prompt_with_attached_changeset(..)
                                                                    // -> tddy-session-split, attached_initial_prompt
```

#1670 moved two test functions by hand for the same reason (the operation was not run for them: it stays inside one
crate), out of `tddy-session-lifecycle/src/coding_agent_launcher/headless_tests.rs` into the suite
`headless_subagents_from_spec_acceptance`:

```rust
async fn the_start_up_sweep_removes_what_this_daemon_planned_and_leaves_another_daemons_files() { .. }
async fn a_headless_plan_tags_its_conversations_files_with_this_daemons_durable_id() { .. }
```

#1711 moved three inline tests by hand, out of `tddy-tools/src/exec_tool_admission.rs` into the suite
`tddy-tools/whole/tests/exec_tool_admission_acceptance.rs`. `check --deep` was run for each, one item a
plan, and answered each with:

```
tddy-tools: the index daemon refused this run (InvalidArgument): plan is malformed: `tddy_tools_whole`
is in `tddy_tools_whole`, and the anchor is in `tddy_tools`: `move_item` stays inside one crate
```

```rust
#[test]
fn a_project_home_session_is_advertised_its_read_only_tools_and_the_project_home_tools() { .. }
fn an_ordinary_session_is_advertised_the_exec_catalog_without_the_project_home_tools() { .. }
fn an_admitted_answer_is_advertised_exactly_as_the_daemon_gave_it() { .. }
```
