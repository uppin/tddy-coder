//! The open `BUILD.yaml` schema and manifest loading — the build interface's
//! ([`tddy_build_api::api::manifest`]), re-exported at the old path for the engine;
//! new code should name the interface. The schema's unit tests stay here, through
//! the re-exports.

pub use tddy_build_api::api::manifest::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manifest_without_the_bsp_fields_still_parses_with_empty_defaults() {
        // Given — an existing manifest predating tags/languages/capabilities.
        let yaml = "schema_version: 1\ntargets:\n  - id: \"p:lib\"\n    name: Lib\n    \
                    config: { type: rust_library, package: p }\n";

        // When
        let manifest = load_build_manifest(yaml).expect("manifest parses");

        // Then — back-compat: the new fields default to empty / absent.
        let t = &manifest.targets[0];
        assert!(t.tags.is_empty());
        assert!(t.languages.is_empty());
        assert_eq!(t.capabilities, None);
    }

    #[test]
    fn a_manifest_parses_declared_tags_languages_and_capabilities() {
        // Given
        let yaml = "schema_version: 1\ntargets:\n  - id: \"p:lib\"\n    name: Lib\n    \
                    tags: [library, core]\n    languages: [rust]\n    \
                    capabilities: { compile: true, test: true, run: false, debug: false }\n    \
                    config: { type: rust_library, package: p }\n";

        // When
        let t = load_build_manifest(yaml).expect("parses").targets.remove(0);

        // Then
        assert_eq!(t.tags, vec!["library".to_string(), "core".to_string()]);
        assert_eq!(t.languages, vec!["rust".to_string()]);
        let caps = t.capabilities.expect("capabilities present");
        assert!(caps.compile && caps.test && !caps.run && !caps.debug);
    }
}
