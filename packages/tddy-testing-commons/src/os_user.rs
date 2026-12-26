//! The OS user a test process runs as.

use std::path::PathBuf;

/// An entry of the passwd database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsUser {
    pub name: String,
    pub home: PathBuf,
}

/// The user this test process runs as, from the passwd database, so it resolves under Bazel's empty
/// environment too. Tests that run at the same time may all call it.
///
/// # Panics
/// When the process's uid has no passwd entry.
#[must_use]
pub fn this_os_user() -> OsUser {
    // TODO: `getpwuid` answers from storage every caller shares; look the entry up with `getpwuid_r`
    // SAFETY: a null entry is refused before it is read.
    unsafe {
        let entry = libc::getpwuid(libc::geteuid());
        assert!(!entry.is_null(), "this process's uid has a passwd entry");
        let text = |field| {
            std::ffi::CStr::from_ptr(field)
                .to_string_lossy()
                .into_owned()
        };
        OsUser {
            name: text((*entry).pw_name),
            home: PathBuf::from(text((*entry).pw_dir)),
        }
    }
}
