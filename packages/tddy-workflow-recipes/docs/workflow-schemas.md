# Workflow schemas and protos (`tddy-workflow-recipes`)

## Purpose

This crate owns the **JSON Schema** contracts under **`generated/{recipe}/`**, the **Protocol Buffer** sources under **`proto/`**, and the **`goals.json`** registry that ties each CLI goal to a schema file and a proto basename.

## Registry (`goals.json`)

Each entry contains:

- **`name`** — CLI goal string (e.g. `post-green-review`, `evaluate-changes`, `validate`).
- **`schema`** — File under `generated/{recipe}/` (e.g. `evaluate.schema.json`).
- **`proto`** — File under `proto/` (e.g. `evaluate_changes.proto`).

Session utilities such as **`tddy-tools set-session-context`** are **not** listed here; they have no embedded JSON Schema in the manifest. The **`changeset-workflow`** goal is listed here: it validates JSON for **`tddy-tools persist-changeset-workflow`** (changeset **`workflow`** block), not for a workflow engine goal id in the graph.

The build script validates that every referenced schema and proto file exists under `generated/{recipe}/`, writes **`generated/schema-manifest.json`** (includes `proto` per goal), and emits **`generated/proto_basenames.rs`** for `schema_pipeline::expected_proto_basenames()`.

The manifest is byte-identical whichever packages a cargo invocation builds alongside this one: its
objects are assembled with their keys inserted in sorted order, which `serde_json` writes the same
with or without its `preserve_order` feature — a feature any other crate in the same build (tree-sitter,
schemars, the tauri crates) can switch on. The committed file therefore only changes when
`goals.json` does.

## Module `schema_pipeline`

Exposes **`proto_root()`**, **`expected_proto_basenames()`**, and **`generated_manifest_path()`** for tests and diagnostics.

## Tests

- **`tests/goals_contract.rs`** — `goals.json` names match `generated/schema-manifest.json`; count matches proto basename list.
- **`tests/proto_goal_files.rs`** — Expected proto files exist; generated manifest exists.
- **`tests/proto_workflow_contracts.rs`** — `proto/` directory exists.

## Editing contracts

1. Edit **`goals.json`** together with the matching **`.schema.json`** (under `generated/{recipe}/`) and **`.proto`** files.
2. Run **`scripts/bazel-run.sh build //packages/tddy-workflow-recipes:all`** (or any build that compiles **`tddy-tools`**) to re-validate.
3. Run **`./test -p tddy-tools -p tddy-tools-cli -p tddy-workflow-recipes`** (`tddy-tools-cli` holds the suites that run `tddy-tools get-schema` / `list-schemas` / `submit` against the built binary).

## Related

- [Workflow JSON Schemas (feature)](../../../../docs/ft/coder/workflow-json-schemas.md)  
- [GitHub pull request tools (MCP)](../../../../docs/ft/coder/github-pr-tools-mcp.md) — optional **`github_pr_tools_metadata`** on **`changeset-workflow`**  
- [Workflow recipes (feature)](../../../../docs/ft/coder/workflow-recipes.md)  
