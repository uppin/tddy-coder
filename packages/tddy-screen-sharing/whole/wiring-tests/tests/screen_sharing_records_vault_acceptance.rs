//! What a screen-sharing target's record guarantees once it is sealed in a real credential store.

use tddy_credentials::{CredentialStore, SecretString, VaultError};
use tddy_screen_sharing::screen_sharing_records::{record_for, screen_sharing_provider};
use tddy_service_interface::proto::screen_sharing::{Protocol, ScreenSharingTarget};

const A_DESKTOP_PASSWORD: &str = "the-desktop-password";
const WRITTEN_AT: u64 = 1_758_240_000;
const AN_OPERATOR: &str = "an-operator";

fn a_vnc_target() -> ScreenSharingTarget {
    ScreenSharingTarget {
        id: "target-0a1b".to_string(),
        label: "dev box".to_string(),
        host: "10.0.0.5".to_string(),
        port: 5900,
        protocol: Protocol::Vnc as i32,
        username: "ada".to_string(),
        x11_display: None,
        domain: String::new(),
        device_id: String::new(),
    }
}

/// Tampering with a stored target's `host` fails the open rather than redirecting the connection.
///
/// This goes through the **real** sealed file rather than the mapping alone, because the claim is
/// about where `host` lives relative to the ciphertext. `screen_sharing_vault.rs` — the file this
/// node retires — keeps a target's label and host in cleartext beside the sealed password, so
/// anyone who can write that file can point a desktop connection somewhere else and anyone who can
/// read it learns which machines the operator reaches. Neither is possible here.
#[test]
fn tampering_with_a_stored_targets_host_fails_the_open() {
    // Given a desktop sealed into a real credential store
    let storage = tempfile::tempdir().expect("a storage directory");
    let path = CredentialStore::path_in(storage.path(), AN_OPERATOR);
    let passphrase = SecretString::new("the-passphrase-the-operator-chose");
    let vault = CredentialStore::create_on(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        &path,
        &passphrase,
        AN_OPERATOR,
    )
    .expect("a fresh store is created");
    vault
        .put(record_for(&a_vnc_target(), A_DESKTOP_PASSWORD, WRITTEN_AT))
        .expect("sealing a desktop");

    // When somebody who can write the file redirects the desktop's host
    let sealed = std::fs::read_to_string(&path).expect("the sealed file");
    assert!(
        !sealed.contains("10.0.0.5"),
        "the host must not be readable in the sealed file"
    );
    tamper_with_the_first_sealed_record(&path);

    // Then the store refuses to open it — never a target with a host somebody else chose
    let reopened = CredentialStore::open_with_passphrase_on(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        &path,
        &passphrase,
        AN_OPERATOR,
    )
    .expect("the header still opens")
    .list(Some(&screen_sharing_provider()));

    assert_eq!(reopened, Err(VaultError::Crypto));
}

/// Flip the first sealed record's ciphertext, as a writer of the file would to change what it says.
fn tamper_with_the_first_sealed_record(path: &std::path::Path) {
    let mut file: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).expect("the sealed file")).expect("JSON");
    let ciphertext = file["records"][0]["ciphertext"]
        .as_str()
        .expect("a sealed record")
        .to_string();
    file["records"][0]["ciphertext"] = serde_json::Value::String(format!("00{ciphertext}"));
    std::fs::write(path, serde_json::to_vec_pretty(&file).expect("JSON")).expect("tampered file");
}
