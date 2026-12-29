//! The host's side of the [`Vm`] boundary: the port and its values live in the crate's interface
//! (`tddy_vm_api`) and are re-exported here; picking this host's accelerator opens `/dev/kvm`, so it
//! stays with the implementation.

pub use crate::api::{
    ForwardHandle, PortForward, RunningVm, UefiFirmware, VerifyResult, Vm, VmAccel, VmArch,
    VmConfig, VmError, VmLogin,
};

/// The best accelerator this host offers. An explicit constructor used to populate a
/// manifest: the launcher itself never guesses, it emits whatever the manifest says.
///
/// On Linux this asks whether `/dev/kvm` can actually be **opened**, not merely whether it
/// exists. The node is present on any host with the module loaded, but it is `root:kvm 0660`
/// (often with an ACL naming particular users), so an account outside that group sees the file
/// and cannot use it. Reporting `Kvm` there produces a manifest QEMU refuses to start, and the
/// failure surfaces as an opaque emulator exit rather than "you are not in group kvm" —
/// whereas falling back to `Tcg` boots correctly, just slowly.
pub fn host_default_accel() -> VmAccel {
    if cfg!(target_os = "macos") {
        VmAccel::Hvf
    } else if cfg!(target_os = "linux") && kvm_is_usable() {
        VmAccel::Kvm
    } else {
        VmAccel::Tcg
    }
}

/// Whether this process can open `/dev/kvm` for the read/write access QEMU needs.
fn kvm_is_usable() -> bool {
    // A device probe, not a filesystem read: opening /dev/kvm read/write is the act
    // itself, so it stays on `libc` like the port's other descriptor acts.
    #[cfg(unix)]
    {
        let path = std::ffi::CString::new("/dev/kvm").expect("a static path");
        let fd = unsafe { libc::open(path.as_ptr(), libc::O_RDWR | libc::O_CLOEXEC) };
        if fd < 0 {
            return false;
        }
        unsafe { libc::close(fd) };
        true
    }
    #[cfg(not(unix))]
    {
        false
    }
}
