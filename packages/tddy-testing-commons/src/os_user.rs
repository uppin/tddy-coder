//! The OS user a test process runs as.

use std::path::PathBuf;

/// An entry of the passwd database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsUser {
    pub name: String,
    pub home: PathBuf,
}

/// The user this test process runs as, from the passwd database, so it resolves under Bazel's empty
/// environment too. Tests that run at the same time may all call it: the entry is read through
/// `getpwuid_r` into a buffer this call owns, never from the storage every `getpw*` caller shares.
///
/// # Panics
/// When the lookup fails, or the process's uid has no passwd entry. Either panic names the uid.
#[must_use]
pub fn this_os_user() -> OsUser {
    // SAFETY: reads this process's own effective uid; the call cannot fail.
    let uid = unsafe { libc::geteuid() };
    let mut capacity = 1024_usize;
    loop {
        let mut buffer = vec![0_u8; capacity];
        let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
        let mut result: *mut libc::passwd = std::ptr::null_mut();
        // SAFETY: `buffer` is owned by this call and outlives it; `entry` and `result` are written
        // by `getpwuid_r` and read below, before `buffer` is dropped.
        let errno = unsafe {
            libc::getpwuid_r(
                uid,
                &mut entry,
                buffer.as_mut_ptr().cast(),
                buffer.len(),
                &mut result,
            )
        };
        if errno == libc::ERANGE {
            // The entry did not fit; ask again with a buffer twice the size.
            capacity *= 2;
            continue;
        }
        assert!(
            errno == 0,
            "the passwd lookup of uid {uid} failed (errno {errno})"
        );
        assert!(
            !result.is_null(),
            "the passwd database has an entry for uid {uid}"
        );
        // SAFETY: `result` is non-null and points at `entry`, whose string fields are NUL-terminated
        // and live in `buffer`, which is still alive here.
        let text = |field: *const libc::c_char| {
            unsafe { std::ffi::CStr::from_ptr(field) }
                .to_string_lossy()
                .into_owned()
        };
        // SAFETY: `result` is non-null and points at a fully initialised `passwd`.
        let read = unsafe { &*result };
        return OsUser {
            name: text(read.pw_name),
            home: PathBuf::from(text(read.pw_dir)),
        };
    }
}
