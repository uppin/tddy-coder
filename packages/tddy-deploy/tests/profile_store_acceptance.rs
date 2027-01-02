//! Each daemon owns its deployment profiles on disk (`#remote-deploy` 2/8).
//!
//! Profiles are YAML files under the daemon's data dir. A write is validated and refused with the
//! field it breaks; a file edited by hand is seen on the next list, and an invalid one is listed
//! with its reason rather than dropped.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-profile-store.md

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::json;
use tddy_deploy::api::{
    DeployProfile, InvalidProfile, ProfileEntry, ProfileError, ProfileStore, Runner,
};
use tddy_deploy::profile_store::FileProfileStore;
use tempfile::TempDir;

/// A daemon's data dir with a profile store over its `deploy-profiles/`.
struct ADaemon {
    data: TempDir,
}

fn a_daemon() -> ADaemon {
    ADaemon {
        data: TempDir::new().unwrap(),
    }
}

impl ADaemon {
    fn profiles_dir(&self) -> PathBuf {
        self.data.path().join("deploy-profiles")
    }

    /// A store as a freshly started daemon opens it.
    fn store(&self) -> FileProfileStore {
        FileProfileStore::new(tddy_fs_testing::disk_fs(), self.profiles_dir())
    }

    /// The operator writes a profile file by hand.
    fn write_by_hand(&self, id: &str, yaml: &str) {
        std::fs::create_dir_all(self.profiles_dir()).unwrap();
        std::fs::write(self.profiles_dir().join(format!("{id}.yaml")), yaml).unwrap();
    }
}

/// The iOS simulator profile of the design: installs the `.app` and opens the dev-client URL.
fn the_ios_simulator_profile() -> DeployProfile {
    DeployProfile {
        id: "ios-sim-dev-client".to_string(),
        name: "iOS simulator — Expo dev client".to_string(),
        summary: "Installs the .app on a booted simulator and opens the dev-client URL".to_string(),
        runner: Runner::Script,
        command: vec![
            "xcrun".to_string(),
            "simctl".to_string(),
            "install".to_string(),
            "booted".to_string(),
            "{{input.app}}".to_string(),
        ],
        target_dir: "~/tddy-deploy/ios-sim".to_string(),
        environment: BTreeMap::from([("EXPO_TOKEN".to_string(), "secret".to_string())]),
        input_schema: json!({
            "type": "object",
            "required": ["app"],
            "properties": {
                "app": {"type": "string", "x-tddy-transfer": "directory"},
                "metro_port": {"type": "integer", "x-tddy-route": true}
            }
        }),
        output_schema: Some(json!({
            "type": "object",
            "properties": {"pid": {"type": "integer"}}
        })),
    }
}

fn the_field_refused(result: Result<(), ProfileError>) -> String {
    match result {
        Err(ProfileError::Invalid { field, .. }) => field,
        other => panic!("expected the profile to be refused, got {other:?}"),
    }
}

#[test]
fn a_put_profile_is_listed_and_read_back_unchanged() {
    // Given
    let daemon = a_daemon();
    let store = daemon.store();

    // When
    store
        .put(the_ios_simulator_profile())
        .expect("a valid profile is written");

    // Then
    assert_eq!(
        store.list().unwrap(),
        vec![ProfileEntry::Valid(the_ios_simulator_profile())]
    );
    assert_eq!(
        store.get("ios-sim-dev-client").unwrap(),
        the_ios_simulator_profile()
    );
}

#[test]
fn profiles_survive_a_new_store_over_the_same_directory() {
    // Given
    let daemon = a_daemon();
    daemon.store().put(the_ios_simulator_profile()).unwrap();

    // When
    let restarted = daemon.store();

    // Then
    assert_eq!(
        restarted.get("ios-sim-dev-client").unwrap(),
        the_ios_simulator_profile()
    );
    assert!(
        daemon
            .profiles_dir()
            .join("ios-sim-dev-client.yaml")
            .is_file(),
        "one YAML file per profile, named by its id"
    );
}

#[test]
fn a_profile_file_written_by_hand_is_listed_on_the_next_list() {
    // Given
    let daemon = a_daemon();
    let store = daemon.store();
    assert!(store.list().unwrap().is_empty());

    // When
    daemon.write_by_hand(
        "server-code",
        r#"
id: server-code
name: Server code to /opt/app
runner: service
command: [node, dist/index.js]
target_dir: /opt/app
input_schema: {type: object, properties: {bundle: {type: string, x-tddy-transfer: directory}}}
"#,
    );

    // Then
    let listed = store.list().unwrap();
    assert_eq!(listed.len(), 1);
    match &listed[0] {
        ProfileEntry::Valid(profile) => {
            assert_eq!(profile.id, "server-code");
            assert_eq!(profile.runner, Runner::Service);
            assert_eq!(profile.output_schema, None);
        }
        other => panic!("expected a valid profile, got {other:?}"),
    }
}

#[test]
fn an_invalid_profile_file_is_listed_as_invalid_with_the_reason() {
    // Given
    let daemon = a_daemon();
    daemon.write_by_hand("broken", "id: broken\nname: [not, a, string\n");
    daemon.store().put(the_ios_simulator_profile()).unwrap();

    // When
    let listed = daemon.store().list().unwrap();

    // Then
    assert_eq!(listed.len(), 2, "an invalid file is listed, not dropped");
    match &listed[0] {
        ProfileEntry::Invalid(InvalidProfile { id, reason }) => {
            assert_eq!(id, "broken");
            assert!(!reason.is_empty(), "the reason is given");
        }
        other => panic!("expected the broken file first (ordered by id), got {other:?}"),
    }
    assert!(matches!(
        daemon.store().get("broken"),
        Err(ProfileError::Invalid { .. })
    ));
}

#[test]
fn an_input_schema_that_does_not_compile_is_refused_naming_the_error() {
    // Given
    let store = a_daemon().store();
    let mut profile = the_ios_simulator_profile();
    profile.input_schema = json!({"type": "no-such-type"});

    // When
    let refused = store.put(profile);

    // Then
    assert_eq!(the_field_refused(refused), "input_schema");
}

#[test]
fn an_output_schema_that_does_not_compile_is_refused() {
    // Given
    let store = a_daemon().store();
    let mut profile = the_ios_simulator_profile();
    profile.output_schema = Some(json!({"type": 7}));

    // When
    let refused = store.put(profile);

    // Then
    assert_eq!(the_field_refused(refused), "output_schema");
}

#[test]
fn a_command_placeholder_naming_no_input_is_refused() {
    // Given
    let store = a_daemon().store();
    let mut profile = the_ios_simulator_profile();
    profile.command.push("{{input.no_such_input}}".to_string());

    // When
    let refused = store.put(profile);

    // Then
    assert_eq!(the_field_refused(refused), "command");
}

#[test]
fn a_transfer_keyword_on_a_non_string_input_is_refused() {
    // Given
    let store = a_daemon().store();
    let mut profile = the_ios_simulator_profile();
    profile.input_schema["properties"]["count"] =
        json!({"type": "integer", "x-tddy-transfer": "file"});

    // When
    let refused = store.put(profile);

    // Then
    assert_eq!(the_field_refused(refused), "input_schema");
}

#[test]
fn a_route_keyword_on_a_non_integer_input_is_refused() {
    // Given
    let store = a_daemon().store();
    let mut profile = the_ios_simulator_profile();
    profile.input_schema["properties"]["host"] = json!({"type": "string", "x-tddy-route": true});

    // When
    let refused = store.put(profile);

    // Then
    assert_eq!(the_field_refused(refused), "input_schema");
}

#[test]
fn an_id_outside_the_allowed_characters_is_refused() {
    // Given
    let store = a_daemon().store();

    // Then
    for id in ["../escape", "Upper", "", "has space", &"a".repeat(65)] {
        let mut profile = the_ios_simulator_profile();
        profile.id = id.to_string();
        assert_eq!(the_field_refused(store.put(profile)), "id", "id {id:?}");
    }
}

#[test]
fn deleting_a_profile_removes_its_file() {
    // Given
    let daemon = a_daemon();
    let store = daemon.store();
    store.put(the_ios_simulator_profile()).unwrap();

    // When
    let deleted = store.delete("ios-sim-dev-client").unwrap();

    // Then
    assert!(deleted);
    assert!(!daemon
        .profiles_dir()
        .join("ios-sim-dev-client.yaml")
        .exists());
    assert!(!store.delete("ios-sim-dev-client").unwrap(), "deleted once");
    assert!(matches!(
        store.get("ios-sim-dev-client"),
        Err(ProfileError::NotFound(_))
    ));
}
