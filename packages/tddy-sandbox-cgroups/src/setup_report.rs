//! Which step of the child's jail setup failed, so the spawn error can name it and the path.
//!
//! `Command::spawn` brings back only the errno of a failed `pre_exec`, so the child writes the step to
//! a pipe of its own before it returns the error. The child's half is one `write(2)` of a fixed-size
//! record: it runs between `fork` and `exec`.

use std::os::fd::{AsRawFd, BorrowedFd, OwnedFd, RawFd};
use std::path::PathBuf;

use nix::fcntl::OFlag;
use nix::mount::MsFlags;

/// A step of the jail setup. The bind steps carry the index of their mount.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SetupStep {
    UserNamespace,
    IdMaps,
    Namespaces,
    PrivateRoot,
    Loopback,
    Bind(u16),
    Remount(u16),
}

impl SetupStep {
    fn encode(self) -> [u8; 3] {
        let (code, index) = match self {
            Self::UserNamespace => (1, 0),
            Self::IdMaps => (2, 0),
            Self::Namespaces => (3, 0),
            Self::PrivateRoot => (4, 0),
            Self::Loopback => (5, 0),
            Self::Bind(index) => (6, index),
            Self::Remount(index) => (7, index),
        };
        let [low, high] = u16::to_le_bytes(index);
        [code, low, high]
    }

    fn decode([code, low, high]: [u8; 3]) -> Option<Self> {
        let index = u16::from_le_bytes([low, high]);
        Some(match code {
            1 => Self::UserNamespace,
            2 => Self::IdMaps,
            3 => Self::Namespaces,
            4 => Self::PrivateRoot,
            5 => Self::Loopback,
            6 => Self::Bind(index),
            7 => Self::Remount(index),
            _ => return None,
        })
    }

    /// What the step was doing, naming the paths of its mount.
    fn describe(self, mounts: &[(PathBuf, PathBuf, MsFlags)]) -> String {
        let paths = |index: u16| {
            mounts.get(usize::from(index)).map_or_else(
                || ("?".to_string(), "?".to_string()),
                |(source, target, _)| (source.display().to_string(), target.display().to_string()),
            )
        };
        match self {
            Self::UserNamespace => "creating the user namespace".to_string(),
            Self::IdMaps => "mapping the user into the user namespace".to_string(),
            Self::Namespaces => "creating the mount and network namespaces".to_string(),
            Self::PrivateRoot => "making / private in the mount namespace".to_string(),
            Self::Loopback => "bringing up the loopback interface".to_string(),
            Self::Bind(index) => {
                let (source, target) = paths(index);
                format!("binding {source} onto {target}")
            }
            Self::Remount(index) => format!("remounting {}", paths(index).1),
        }
    }
}

/// The pipe the child names its failed step on. Both ends are close-on-exec, so the confined process
/// never holds them; the parent's read never blocks.
pub(crate) struct SetupReport {
    read: OwnedFd,
    write: OwnedFd,
}

impl SetupReport {
    pub(crate) fn new() -> std::io::Result<Self> {
        let (read, write) = nix::unistd::pipe2(OFlag::O_CLOEXEC | OFlag::O_NONBLOCK)
            .map_err(|e| std::io::Error::from_raw_os_error(e as i32))?;
        Ok(Self { read, write })
    }

    /// The child's half, to move into `pre_exec`. Valid for as long as `self` is.
    pub(crate) fn writer(&self) -> SetupWriter {
        SetupWriter(self.write.as_raw_fd())
    }

    /// The error message of a failed spawn: the step the child named, or, when it named none, the
    /// start of `program` itself (its working directory, or `execve`).
    pub(crate) fn failure(
        &self,
        error: &std::io::Error,
        program: &str,
        mounts: &[(PathBuf, PathBuf, MsFlags)],
    ) -> String {
        let mut record = [0u8; 3];
        let step = match nix::unistd::read(&self.read, &mut record) {
            Ok(3) => SetupStep::decode(record),
            _ => None,
        };
        failure_message(step, error, program, mounts)
    }
}

/// The child's end of a [`SetupReport`].
#[derive(Clone, Copy)]
pub(crate) struct SetupWriter(RawFd);

impl SetupWriter {
    /// Pass `result` through, naming `step` to the parent when it is an error.
    pub(crate) fn step<T>(self, step: SetupStep, result: std::io::Result<T>) -> std::io::Result<T> {
        if result.is_err() {
            // SAFETY: the descriptor is the parent's `SetupReport`, open across the fork.
            let fd = unsafe { BorrowedFd::borrow_raw(self.0) };
            // A report that cannot be written leaves the errno, which is returned either way.
            let _ = nix::unistd::write(fd, &step.encode());
        }
        result
    }
}

fn failure_message(
    step: Option<SetupStep>,
    error: &std::io::Error,
    program: &str,
    mounts: &[(PathBuf, PathBuf, MsFlags)],
) -> String {
    let doing = step.map_or_else(
        || format!("starting {program}"),
        |step| step.describe(mounts),
    );
    let hint = match step {
        Some(SetupStep::UserNamespace | SetupStep::IdMaps) => {
            " (the host may forbid unprivileged user namespaces)"
        }
        _ => "",
    };
    format!("spawn sandbox runner in cgroups jail failed: {doing}: {error}{hint}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused() -> std::io::Error {
        std::io::Error::from_raw_os_error(libc::EPERM)
    }

    fn a_resolv_conf_mount() -> Vec<(PathBuf, PathBuf, MsFlags)> {
        vec![(
            PathBuf::from("/etc/resolv.conf"),
            PathBuf::from("/etc/resolv.conf"),
            MsFlags::MS_BIND,
        )]
    }

    #[test]
    fn a_failed_step_is_named_with_its_path() {
        // Given
        let report = SetupReport::new().unwrap();
        let _ = report
            .writer()
            .step::<()>(SetupStep::Remount(0), Err(refused()));

        // When
        let message = report.failure(&refused(), "/bin/sh", &a_resolv_conf_mount());

        // Then
        assert_eq!(
            message,
            "spawn sandbox runner in cgroups jail failed: remounting /etc/resolv.conf: \
             Operation not permitted (os error 1)"
        );
    }

    #[test]
    fn a_failure_after_the_setup_names_the_program() {
        // Given no step was reported
        let report = SetupReport::new().unwrap();
        let _ = report.writer().step(SetupStep::Loopback, Ok(()));

        // When
        let message = report.failure(&refused(), "/bin/sh", &[]);

        // Then
        assert_eq!(
            message,
            "spawn sandbox runner in cgroups jail failed: starting /bin/sh: \
             Operation not permitted (os error 1)"
        );
    }

    #[test]
    fn only_a_user_namespace_step_blames_the_host_for_forbidding_them() {
        // When
        let message = failure_message(Some(SetupStep::IdMaps), &refused(), "/bin/sh", &[]);

        // Then
        assert!(
            message.ends_with("(the host may forbid unprivileged user namespaces)"),
            "{message}"
        );
    }
}
