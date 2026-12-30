//! The real build engine behind the catalog provider: discovery over a repo's `BUILD.yaml`
//! files, each target projected into a rich catalog entry.

use std::sync::Arc;

use tddy_build::{BuildEngine, TddyBuildEngine};
use tddy_session_catalog::BuildCatalogProvider;

/// The provider the daemon registers, over the real disk and the real build engine.
fn a_provider() -> Arc<dyn BuildCatalogProvider> {
    let engine: Arc<dyn BuildEngine> = Arc::new(TddyBuildEngine::plain(
        tddy_fs_testing::disk_fs(),
        std::sync::Arc::new(tddy_task::TaskRegistryFactory),
        std::sync::Arc::new(tddy_actions::ProcessRuntime),
        std::sync::Arc::new(tddy_actions::tool::ProcessToolHost::new(
            tddy_fs_testing::disk_fs(),
        )),
    ));
    tddy_bsp::build_catalog_provider(
        engine,
        std::sync::Arc::new(tddy_build_plugins::plugin_registry()),
    )
}

/// Discovery flattens every `BUILD.yaml` target into a catalog entry, projecting `package`
/// from the id prefix (before `:`) and recording the manifest path as `source_path`.
#[test]
fn discovers_build_targets_from_build_yaml_with_package_projected_from_the_id() {
    // Given — a repo with a BUILD.yaml declaring two targets under `packages/foo`.
    let repo = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(repo.path().join("packages/foo")).expect("mkdir");
    std::fs::write(
        repo.path().join("packages/foo/BUILD.yaml"),
        "schema_version: 1\n\
         targets:\n\
         \x20 - id: \"packages/foo:binary\"\n\
         \x20   name: Foo binary\n\
         \x20 - id: \"packages/foo:test\"\n\
         \x20   name: Foo tests\n",
    )
    .expect("write BUILD.yaml");

    // When
    let entries = a_provider()
        .discover(repo.path())
        .expect("discover must succeed");

    // Then — both targets, in declaration order, package projected from the id prefix.
    let ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, vec!["packages/foo:binary", "packages/foo:test"]);
    assert_eq!(entries[0].package, "packages/foo");
    assert_eq!(entries[0].name, "Foo binary");
    assert!(
        entries[0].source_path.ends_with("packages/foo/BUILD.yaml"),
        "source_path must point at the BUILD.yaml, was {}",
        entries[0].source_path
    );
}

/// The provider projects the full BSP metadata per target: `config.type`, resolved
/// tags/languages/capabilities, the manifest's base directory, and the lowered action inputs as
/// sources.
#[test]
fn enriches_targets_with_type_capabilities_tags_languages_and_sources() {
    // Given — a rust_library declaring srcs, tags, languages, and capabilities.
    let repo = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(repo.path().join("packages/foo/src")).expect("mkdir");
    std::fs::write(
        repo.path().join("packages/foo/BUILD.yaml"),
        "schema_version: 1\n\
         targets:\n\
         \x20 - id: \"packages/foo:lib\"\n\
         \x20   name: Foo library\n\
         \x20   tags: [library]\n\
         \x20   languages: [rust]\n\
         \x20   deps: [\"packages/core:lib\"]\n\
         \x20   config:\n\
         \x20     type: rust_library\n\
         \x20     package: foo\n\
         \x20     srcs: [\"packages/foo/src/lib.rs\"]\n",
    )
    .expect("write BUILD.yaml");

    // When
    let entries = a_provider()
        .discover(repo.path())
        .expect("discover must succeed");
    let lib = entries
        .iter()
        .find(|e| e.id == "packages/foo:lib")
        .expect("lib target present");

    // Then — the rich projection is populated.
    assert_eq!(lib.target_type.as_deref(), Some("rust_library"));
    assert_eq!(lib.base_dir.as_deref(), Some("packages/foo"));
    assert_eq!(lib.tags, vec!["library".to_string()]);
    assert_eq!(lib.languages, vec!["rust".to_string()]);
    assert_eq!(lib.deps, vec!["packages/core:lib".to_string()]);
    assert!(lib.capabilities.compile && lib.capabilities.test);
    assert!(!lib.capabilities.run, "a library is not runnable");
    assert!(
        lib.sources.contains(&"packages/foo/src/lib.rs".to_string()),
        "expected the declared srcs among sources, got {:?}",
        lib.sources
    );
}
