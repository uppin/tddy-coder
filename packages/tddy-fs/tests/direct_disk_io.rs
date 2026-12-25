//! The guard a migrated crate runs over itself: production code reaches disk only through the port.

use std::path::Path;

use tddy_fs_testing::direct_disk_io_in;

#[test]
fn this_crate_itself_is_exempt_only_in_its_disk_adapter() {
    let hits = direct_disk_io_in(Path::new(env!("CARGO_MANIFEST_DIR")));
    assert!(
        hits.iter().all(|h| h.starts_with("src/disk.rs:")),
        "{hits:?}"
    );
    assert!(
        hits.iter().any(|h| h.starts_with("src/disk.rs:")),
        "the real adapter touches disk"
    );
}
