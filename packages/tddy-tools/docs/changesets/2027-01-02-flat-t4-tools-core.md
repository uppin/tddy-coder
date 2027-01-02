# 2027-01-02 — `tddy-tools` is given the relay and the session actions

**Type:** Refactor

- The toolcall relay client (`ToolcallClient`) and the session actions of a session directory (`SessionDirActions`) are ports,
  installed once by the program with `host_ports::install_host_ports`. A call without them is an error.
- `run_list_models` and `list_agent_models` take the models adapters (`&dyn LaunchAdapterRegistry`).
- The authoring prompt (`action_authoring`), the models JSON (`list_models::models_json`) and the session-context merge
  (`session_context`) are this crate's.
- The suites that need the real ports or adapters are in `tddy-tools/whole`.
