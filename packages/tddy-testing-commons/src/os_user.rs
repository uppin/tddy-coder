//! The OS user a test process runs as, and the passwd entries of other accounts.

use std::path::PathBuf;

/// An entry of the passwd database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsUser {
    pub name: String,
    pub home: PathBuf,
    pub uid: libc::uid_t,
    pub gid: libc::gid_t,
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
    lookup(&format!("uid {uid}"), |entry, buffer, result| {
        // SAFETY: `buffer` is owned by this lookup and outlives the call; `entry` and `result`
        // are written by `getpwuid_r` and read by the caller while `buffer` is still alive.
        unsafe { libc::getpwuid_r(uid, entry, buffer.as_mut_ptr().cast(), buffer.len(), result) }
    })
}

/// The passwd entry of the account `name` names.
///
/// # Panics
/// When the lookup fails, or there is no such account. Either panic names the account.
#[must_use]
pub fn os_user_named(name: &str) -> OsUser {
    let c_name = std::ffi::CString::new(name).expect("the account name is a valid C string");
    lookup(name, |entry, buffer, result| {
        // SAFETY: `c_name` is a valid C string, `buffer` is owned by this lookup and outlives
        // the call; `entry` and `result` are written by `getpwnam_r` and read by the caller
        // while `buffer` is still alive.
        unsafe {
            libc::getpwnam_r(
                c_name.as_ptr(),
                entry,
                buffer.as_mut_ptr().cast(),
                buffer.len(),
                result,
            )
        }
    })
}

/// Reads the passwd entry `call` finds, into a buffer this call owns, growing it on `ERANGE`.
/// `who` names the lookup in the panics; `call` runs the underlying `getpw*_r` and answers its
/// errno.
fn lookup<F>(who: &str, call: F) -> OsUser
where
    F: Fn(&mut libc::passwd, &mut [u8], &mut *mut libc::passwd) -> libc::c_int,
{
    // SAFETY: `libc::passwd` is a plain-data C struct; `getpw*_r` writes it whole before any read.
    let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
    let mut capacity = 1024_usize;
    loop {
        let mut buffer = vec![0_u8; capacity];
        let mut result: *mut libc::passwd = std::ptr::null_mut();
        let errno = call(&mut entry, &mut buffer, &mut result);
        if errno == libc::ERANGE {
            // The entry did not fit; ask again with a buffer twice the size.
            capacity *= 2;
            continue;
        }
        assert!(
            errno == 0,
            "the passwd lookup of {who} failed (errno {errno})"
        );
        assert!(
            !result.is_null(),
            "the passwd database has an entry for {who}"
        );
        // SAFETY: `result` is non-null and points at `entry`, whose string fields are NUL-terminated
        // and live in `buffer`, which is still alive here.
        let read = unsafe { &*result };
        let text = |field: *const libc::c_char| {
            // SAFETY: the field is a NUL-terminated string in `buffer`, which is still alive here.
            unsafe { std::ffi::CStr::from_ptr(field) }
                .to_string_lossy()
                .into_owned()
        };
        return OsUser {
            name: text(read.pw_name),
            home: PathBuf::from(text(read.pw_dir)),
            uid: read.pw_uid,
            gid: read.pw_gid,
        };
    }
}
