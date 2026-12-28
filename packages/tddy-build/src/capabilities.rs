//! Build lifecycle modes + resolution of a target's BSP metadata — the build
//! interface's ([`tddy_build_api::api::capabilities`]), re-exported at the old path
//! for the engine; new code should name the interface. The values' unit tests stay
//! here, through the re-exports.

pub use tddy_build_api::api::capabilities::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{load_build_manifest, BuildManifest, BuildTarget};

    fn target(yaml: &str) -> BuildTarget {
        let manifest: BuildManifest = load_build_manifest(yaml).expect("manifest parses");
        manifest.targets.into_iter().next().expect("one target")
    }

    fn one(yaml_target: &str) -> BuildTarget {
        target(&format!("schema_version: 1\ntargets:\n{yaml_target}"))
    }

    #[test]
    fn derives_rust_library_as_a_compilable_testable_library() {
        // Given — a rust_library target with no declared metadata.
        let t = one(
            "  - id: \"p:lib\"\n    name: Lib\n    config: { type: rust_library, package: p }\n",
        );

        // When
        let meta = resolve_target_metadata(&t);

        // Then
        assert_eq!(meta.languages, vec!["rust".to_string()]);
        assert_eq!(meta.tags, vec!["library".to_string()]);
        assert!(meta.capabilities.compile && meta.capabilities.test);
        assert!(!meta.capabilities.run, "a library is not runnable");
    }

    #[test]
    fn derives_rust_binary_as_a_runnable_application() {
        // Given
        let t = one(
            "  - id: \"p:app\"\n    name: App\n    config: { type: rust_binary, package: p }\n",
        );

        // When
        let meta = resolve_target_metadata(&t);

        // Then
        assert_eq!(meta.tags, vec!["application".to_string()]);
        assert!(meta.capabilities.compile && meta.capabilities.test && meta.capabilities.run);
    }

    #[test]
    fn derives_docker_image_as_compile_only() {
        // Given
        let t =
            one("  - id: \"p:img\"\n    name: Img\n    config: { type: docker_image, tag: x }\n");

        // When
        let meta = resolve_target_metadata(&t);

        // Then
        assert!(meta.capabilities.compile);
        assert!(!meta.capabilities.test && !meta.capabilities.run);
    }

    #[test]
    fn declared_capabilities_and_tags_override_derivation() {
        // Given — a rust_binary (would derive run=true) that explicitly forbids run and retags.
        let t = one(
            "  - id: \"p:app\"\n    name: App\n    tags: [service]\n    languages: [rust, proto]\n    \
             capabilities: { compile: true, test: false, run: false, debug: false }\n    \
             config: { type: rust_binary, package: p }\n",
        );

        // When
        let meta = resolve_target_metadata(&t);

        // Then — declared values win over the type-based derivation.
        assert_eq!(meta.tags, vec!["service".to_string()]);
        assert_eq!(
            meta.languages,
            vec!["rust".to_string(), "proto".to_string()]
        );
        assert!(meta.capabilities.compile);
        assert!(
            !meta.capabilities.test,
            "declared test:false wins over derived test:true"
        );
        assert!(!meta.capabilities.run);
    }
}
