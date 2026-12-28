//! The helpers letting recipe plugins declare cacheable inputs/outputs live in the
//! build interface ([`tddy_build_api::api::io`]), re-exported at the old path for the
//! engine; new code should name the interface. Their unit tests stay here, through
//! the re-exports.

pub use tddy_build_api::api::io::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::BuildError;
    use crate::proto::OutputKind;

    #[test]
    fn srcs_become_one_rooted_fileset() {
        // Given
        let srcs = ["src/lib.rs".into(), "Cargo.toml".into()];

        // When
        let sets = srcs_to_inputs(&srcs, "crate");

        // Then
        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0].include, vec!["src/lib.rs", "Cargo.toml"]);
        assert_eq!(sets[0].root, "crate");
    }

    #[test]
    fn empty_srcs_make_no_inputs() {
        // Given / When / Then
        assert!(srcs_to_inputs(&[], "").is_empty());
    }

    #[test]
    fn output_kinds_map_to_proto_and_default_to_file() {
        // Given
        let specs = vec![
            OutputSpec {
                path: "bin/app".into(),
                kind: "file".into(),
            },
            OutputSpec {
                path: "dist".into(),
                kind: "directory".into(),
            },
        ];

        // When
        let decls = outputs_to_decls(&specs).expect("valid kinds");

        // Then
        assert_eq!(decls[0].kind, OutputKind::File as i32);
        assert_eq!(decls[0].path, "bin/app");
        assert_eq!(decls[1].kind, OutputKind::Directory as i32);
    }

    #[test]
    fn invalid_output_kind_errors() {
        // Given
        let specs = vec![OutputSpec {
            path: "x".into(),
            kind: "blob".into(),
        }];

        // When / Then
        assert!(matches!(
            outputs_to_decls(&specs),
            Err(BuildError::Manifest(_))
        ));
    }
}
