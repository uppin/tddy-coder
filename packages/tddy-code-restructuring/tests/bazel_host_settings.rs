//! Every Bazel this crate runs reads the host's own settings.
//!
//! A host that cannot reach the public npm registry names its private one there. Bazel is run with
//! `--nohome_rc`, so without the file it would try the public registry and fail.

use std::ffi::OsString;
use std::path::Path;

use pretty_assertions::assert_eq;
use tddy_code_restructuring::bazel::{startup_options, HOST_SETTINGS};
use tddy_fs_contract::Fs;
use tddy_fs_testing::MemFs;

const HOME: &str = "/home/someone";

#[test]
fn a_host_with_settings_has_them_named_after_the_home_file_is_left_out() {
    let fs = MemFs::new();
    let settings = Path::new(HOME).join(HOST_SETTINGS);
    fs.create_dir_all(settings.parent().expect("the settings are in a directory"))
        .expect("the directory of the settings");
    fs.write(&settings, b"common --downloader_config=/somewhere\n")
        .expect("the settings");

    let options = startup_options(&fs, Some(Path::new(HOME)));

    assert_eq!(
        options,
        [
            OsString::from("--nohome_rc"),
            OsString::from("--bazelrc=/home/someone/.config/bazel/tddy.bazelrc"),
        ]
    );
}

#[test]
fn a_host_without_settings_names_no_file() {
    let options = startup_options(&MemFs::new(), Some(Path::new(HOME)));

    assert_eq!(options, [OsString::from("--nohome_rc")]);
}

#[test]
fn a_user_without_a_home_directory_names_no_file() {
    let options = startup_options(&MemFs::new(), None);

    assert_eq!(options, [OsString::from("--nohome_rc")]);
}
