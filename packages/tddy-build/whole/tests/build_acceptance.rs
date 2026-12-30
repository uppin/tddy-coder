//! Acceptance tests of the `tddy-build` engine over real processes: what an action finds on its
//! `PATH`, what the action cache skips and what a script target prints.

mod support;

use std::sync::Arc;

use support::execute_options;
use tddy_build::executor::execute_target;
use tddy_build::graph::BuildGraph;
use tddy_build::load_build_manifest;
use tddy_build::plugin::PluginRegistry;
use tddy_task_contract::MemTasks;

#[tokio::test]
async fn a_declared_tool_is_on_the_action_path() {
    // Given — the greet script is copied to its own output, and the inline tool names that output
    // as its binary, so the tool's target builds first and its command is on the action's PATH
    let yaml = r#"
schema_version: 1
targets:
  - id: "mytool:build"
    name: "Build the greet tool"
    actions:
      - id: "install"
        description: "copy the greet script to its output"
        type: command
        command: ["sh", "-c", "mkdir -p out && cp toolbin/greet out/greet && chmod +x out/greet"]
        inputs:
          - include: ["toolbin/greet"]
            root: "."
        outputs:
          - path: "out/greet"
            kind: file
  - id: "mytool:tool"
    name: "My Tool"
    config:
      type: tool
      schema_version: 1
      id: mytool
      summary: runs the greet script
      binary:
        command: greet
        target: { target: "mytool:build", path: out/greet }
  - id: "uses:tool"
    name: "Uses Tool"
    actions:
      - id: "run-greet"
        description: "invoke the tool-provided binary"
        type: command
        command: ["greet"]
        tool_dep_ids: ["mytool:tool"]
"#;
    let repo = tempfile::tempdir().expect("tempdir");
    let root = repo.path();
    let toolbin = root.join("toolbin");
    std::fs::create_dir_all(&toolbin).expect("mkdir toolbin");
    let greet = toolbin.join("greet");
    std::fs::write(&greet, "#!/bin/sh\necho GREETED-BY-TOOL\n").expect("write greet");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&greet, std::fs::Permissions::from_mode(0o755))
            .expect("chmod greet");
    }
    let manifest = load_build_manifest(yaml).expect("parse manifest");
    let graph = BuildGraph::from_manifests(vec![manifest]).expect("build graph");

    // When
    let record = execute_target(
        root,
        &graph,
        "uses:tool",
        &execute_options(Arc::new(MemTasks::new())),
        tddy_build::BuildMode::Compile,
        &PluginRegistry::new(),
    )
    .await
    .expect("run tool-dependent target");

    // Then
    assert!(
        record.actions[0].stdout.contains("GREETED-BY-TOOL"),
        "the declared tool's binary must be on the action PATH, got: {:?}",
        record.actions[0].stdout
    );
}

/// A target whose single action appends a line to `marker.txt`, with a declared
/// input + output so the cache can fingerprint and verify it.
const CACHE_DEMO_YAML: &str = r#"
schema_version: 1
targets:
  - id: "cache:demo"
    name: "Cache Demo"
    actions:
      - id: "write"
        description: "append a marker line"
        type: command
        command: ["sh", "-c", "echo run >> marker.txt"]
        inputs:
          - include: ["input.txt"]
            root: "."
        outputs:
          - path: "marker.txt"
            kind: file
"#;

#[tokio::test]
async fn cache_hit_skips_execution() {
    // Given
    let repo = tempfile::tempdir().expect("tempdir");
    let root = repo.path();
    std::fs::write(root.join("input.txt"), "seed").expect("seed input");
    let manifest = load_build_manifest(CACHE_DEMO_YAML).expect("parse manifest");
    let graph = BuildGraph::from_manifests(vec![manifest]).expect("build graph");
    let opts = execute_options(Arc::new(MemTasks::new()));
    let registry = PluginRegistry::new();

    // When
    let first = execute_target(
        root,
        &graph,
        "cache:demo",
        &opts,
        tddy_build::BuildMode::Compile,
        &registry,
    )
    .await
    .expect("first run");

    // Then
    assert!(!first.actions[0].cached, "first run must execute");

    // When
    let second = execute_target(
        root,
        &graph,
        "cache:demo",
        &opts,
        tddy_build::BuildMode::Compile,
        &registry,
    )
    .await
    .expect("second run");

    // Then
    assert!(second.actions[0].cached, "second run must be a cache hit");
    let marker = std::fs::read_to_string(root.join("marker.txt")).expect("marker.txt");
    assert_eq!(marker.lines().count(), 1, "script must run exactly once");
}

#[tokio::test]
async fn cache_miss_on_input_mtime_change() {
    // Given
    let repo = tempfile::tempdir().expect("tempdir");
    let root = repo.path();
    std::fs::write(root.join("input.txt"), "seed").expect("seed input");
    let manifest = load_build_manifest(CACHE_DEMO_YAML).expect("parse manifest");
    let graph = BuildGraph::from_manifests(vec![manifest]).expect("build graph");
    let opts = execute_options(Arc::new(MemTasks::new()));
    let registry = PluginRegistry::new();

    // When
    let first = execute_target(
        root,
        &graph,
        "cache:demo",
        &opts,
        tddy_build::BuildMode::Compile,
        &registry,
    )
    .await
    .expect("first run");

    // Then
    assert!(!first.actions[0].cached);

    // Given — change the input so its fingerprint differs.
    std::fs::write(root.join("input.txt"), "seed-changed-larger").expect("rewrite input");

    // When
    let second = execute_target(
        root,
        &graph,
        "cache:demo",
        &opts,
        tddy_build::BuildMode::Compile,
        &registry,
    )
    .await
    .expect("second run");

    // Then
    assert!(
        !second.actions[0].cached,
        "changed input must invalidate the cache"
    );
    let marker = std::fs::read_to_string(root.join("marker.txt")).expect("marker.txt");
    assert_eq!(
        marker.lines().count(),
        2,
        "script must run again after input change"
    );
}

#[tokio::test]
async fn build_executes_script_target() {
    // Given
    let yaml = r#"
schema_version: 1
targets:
  - id: "hello:script"
    name: "Hello"
    config:
      type: script
      command: ["echo", "hello-from-script"]
"#;
    let repo = tempfile::tempdir().expect("tempdir");
    let manifest = load_build_manifest(yaml).expect("parse manifest");
    let graph = BuildGraph::from_manifests(vec![manifest]).expect("build graph");

    // When
    let record = execute_target(
        repo.path(),
        &graph,
        "hello:script",
        &execute_options(Arc::new(MemTasks::new())),
        tddy_build::BuildMode::Compile,
        &PluginRegistry::new(),
    )
    .await
    .expect("run script target");

    // Then
    assert_eq!(record.actions[0].exit_code, 0);
    assert!(
        record.actions[0].stdout.contains("hello-from-script"),
        "stdout must capture the script output, got: {:?}",
        record.actions[0].stdout
    );
}
