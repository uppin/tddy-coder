//! PTY allocation and `SCM_RIGHTS` file-descriptor handover for `SpawnPty` (`#supervised-rpi5 5/5`).
//!
//! The supervisor allocates the PTY pair itself so the child starts with a controlling terminal
//! without ever holding a descriptor the caller could name: the master crosses to the caller over
//! a caller-owned Unix socket via `SCM_RIGHTS`, and the slave is `dup2`ed onto the child's 0/1/2
//! between `fork` and `exec` (see [`crate::spawn_broker::fork_broker`]).

use std::io;
use std::os::fd::{AsRawFd, BorrowedFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;

/// Open a PTY pair sized `rows` by `cols`, handing the slave to `target_uid:target_gid`.
///
/// The slave is `fchown`ed so the target user may open it after the privilege drop, and the window
/// size is applied up front so the child's first read already sees the right dimensions. The
/// master carries `FD_CLOEXEC`: it is the supervisor's to hand over, and must not survive into an
/// exec'd child (a surviving copy would hold the terminal open past every close).
pub fn open_pty_pair(
    rows: u16,
    cols: u16,
    target_uid: u32,
    target_gid: u32,
) -> io::Result<(OwnedFd, OwnedFd)> {
    let mut master: libc::c_int = -1;
    let mut slave: libc::c_int = -1;
    // SAFETY: `master` and `slave` are valid out-pointers that `openpty` fills on success; the
    // trailing nulls ask for no terminal setup, no termios and no window size yet.
    let rc = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `openpty` succeeded, so both descriptors are freshly owned by this process.
    let (master, slave) = unsafe { (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) };
    set_window_size(&master, rows, cols)?;
    // SAFETY: `fchown` only touches the slave descriptor this process owns.
    if unsafe { libc::fchown(slave.as_raw_fd(), target_uid, target_gid) } == -1 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `F_SETFD` only touches the flags of the master descriptor this process owns.
    if unsafe { libc::fcntl(master.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok((master, slave))
}

/// Apply a `rows` by `cols` window size to a PTY descriptor via `TIOCSWINSZ`.
fn set_window_size(fd: &OwnedFd, rows: u16, cols: u16) -> io::Result<()> {
    let size = libc::winsize {
        ws_row: rows,
        ws_col: cols,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: `ioctl` with `TIOCSWINSZ` only reads `size`.
    if unsafe { libc::ioctl(fd.as_raw_fd(), libc::TIOCSWINSZ as libc::c_ulong, &size) } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Send one file descriptor (`fd`) across a connected Unix domain stream socket using `SCM_RIGHTS`.
pub fn send_fd_over_socket(stream: &UnixStream, fd: BorrowedFd<'_>) -> io::Result<()> {
    let dummy: [u8; 1] = [0];
    let mut iov = libc::iovec {
        iov_base: dummy.as_ptr() as *mut libc::c_void,
        iov_len: dummy.len(),
    };
    // SAFETY: `CMSG_SPACE` only computes a length.
    let cmsg_len = unsafe { libc::CMSG_SPACE(std::mem::size_of::<libc::c_int>() as u32) } as usize;
    let mut cmsg_buf = vec![0u8; cmsg_len];
    let mut header: libc::msghdr = unsafe { std::mem::zeroed() };
    header.msg_iov = &mut iov;
    header.msg_iovlen = 1;
    header.msg_control = cmsg_buf.as_mut_ptr() as *mut libc::c_void;
    // `size_t` on Linux, `socklen_t` on macOS.
    header.msg_controllen = cmsg_buf.len() as _;
    // SAFETY: `header` names one `iovec` and a control buffer of `CMSG_SPACE(c_int)` bytes, so
    // the first (and only) control message has room for one descriptor.
    unsafe {
        let cmsg = libc::CMSG_FIRSTHDR(&header);
        if cmsg.is_null() {
            return Err(io::Error::other("SCM_RIGHTS control buffer too small"));
        }
        (*cmsg).cmsg_level = libc::SOL_SOCKET;
        (*cmsg).cmsg_type = libc::SCM_RIGHTS;
        // `size_t` on Linux, `socklen_t` on macOS.
        (*cmsg).cmsg_len = libc::CMSG_LEN(std::mem::size_of::<libc::c_int>() as u32) as _;
        let raw = fd.as_raw_fd();
        std::ptr::copy_nonoverlapping(
            &raw as *const libc::c_int as *const u8,
            libc::CMSG_DATA(cmsg),
            std::mem::size_of::<libc::c_int>(),
        );
        if libc::sendmsg(stream.as_raw_fd(), &header, 0) == -1 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

/// `recvmsg` flags for the handover: Linux marks the received descriptor close-on-exec atomically
/// (`MSG_CMSG_CLOEXEC`); macOS has no such flag, so [`mark_close_on_exec`] sets it right after.
#[cfg(any(target_os = "linux", target_os = "android"))]
const RECV_FLAGS: libc::c_int = libc::MSG_CMSG_CLOEXEC;
#[cfg(not(any(target_os = "linux", target_os = "android")))]
const RECV_FLAGS: libc::c_int = 0;

/// Nothing to do where `recvmsg` already set `FD_CLOEXEC` ([`RECV_FLAGS`]).
#[cfg(any(target_os = "linux", target_os = "android"))]
#[allow(clippy::unnecessary_wraps)]
fn mark_close_on_exec(_fd: &OwnedFd) -> io::Result<()> {
    Ok(())
}

/// Set `FD_CLOEXEC` on a received descriptor, where `recvmsg` has no flag for it: the window
/// between receipt and this call is the supervisor's own, which forks only from its broker.
#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn mark_close_on_exec(fd: &OwnedFd) -> io::Result<()> {
    // SAFETY: `F_GETFD` / `F_SETFD` only read and write the descriptor's own flags.
    let flags = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_GETFD) };
    if flags == -1 {
        return Err(io::Error::last_os_error());
    }
    if unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFD, flags | libc::FD_CLOEXEC) } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Receive one file descriptor across a connected Unix domain stream socket using `SCM_RIGHTS`.
pub fn recv_fd_over_socket(stream: &UnixStream) -> io::Result<OwnedFd> {
    let mut dummy: [u8; 1] = [0];
    let mut iov = libc::iovec {
        iov_base: dummy.as_mut_ptr() as *mut libc::c_void,
        iov_len: dummy.len(),
    };
    // SAFETY: `CMSG_SPACE` only computes a length.
    let cmsg_len = unsafe { libc::CMSG_SPACE(std::mem::size_of::<libc::c_int>() as u32) } as usize;
    let mut cmsg_buf = vec![0u8; cmsg_len];
    let mut header: libc::msghdr = unsafe { std::mem::zeroed() };
    header.msg_iov = &mut iov;
    header.msg_iovlen = 1;
    header.msg_control = cmsg_buf.as_mut_ptr() as *mut libc::c_void;
    // `size_t` on Linux, `socklen_t` on macOS.
    header.msg_controllen = cmsg_buf.len() as _;
    // SAFETY: `header` names one `iovec` and a control buffer of `CMSG_SPACE(c_int)` bytes;
    // `RECV_FLAGS` marks a received descriptor close-on-exec on arrival where the platform can.
    let received = unsafe { libc::recvmsg(stream.as_raw_fd(), &mut header, RECV_FLAGS) };
    if received == -1 {
        return Err(io::Error::last_os_error());
    }
    if received == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "the peer closed the handover socket without sending a descriptor",
        ));
    }
    // SAFETY: `header` is the one `recvmsg` just filled; walking its control messages only reads
    // that buffer.
    unsafe {
        let mut cmsg = libc::CMSG_FIRSTHDR(&header);
        while !cmsg.is_null() {
            if (*cmsg).cmsg_level == libc::SOL_SOCKET && (*cmsg).cmsg_type == libc::SCM_RIGHTS {
                let data = libc::CMSG_DATA(cmsg);
                let raw = std::ptr::read_unaligned(data as *const libc::c_int);
                if raw < 0 {
                    return Err(io::Error::other("received an invalid descriptor"));
                }
                let received = OwnedFd::from_raw_fd(raw);
                mark_close_on_exec(&received)?;
                return Ok(received);
            }
            cmsg = libc::CMSG_NXTHDR(&header, cmsg);
        }
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "no SCM_RIGHTS descriptor arrived with the handover",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::os::fd::AsFd;

    #[test]
    fn send_and_recv_fd_over_socket_round_trips_a_descriptor() {
        // Given a connected Unix socketpair and a pipe whose read end will be handed across
        let (sender_sock, receiver_sock) = UnixStream::pair().expect("socketpair");
        let (mut pipe_writer, pipe_reader) = UnixStream::pair().expect("data pair");
        pipe_writer.write_all(b"pty-ok").expect("write");

        // When sending the descriptor over `SCM_RIGHTS` and receiving it on the peer
        send_fd_over_socket(&sender_sock, pipe_reader.as_fd()).expect("send fd");
        let received_fd = recv_fd_over_socket(&receiver_sock).expect("recv fd");
        let mut received: UnixStream = received_fd.into();
        let mut buf = [0u8; 6];
        received
            .read_exact(&mut buf)
            .expect("read from received fd");

        // Then the received descriptor reads the exact bytes written to the original peer
        assert_eq!(&buf, b"pty-ok");
    }

    #[test]
    fn a_received_descriptor_is_close_on_exec() {
        // Given a descriptor handed across a connected Unix socketpair
        let (sender_sock, receiver_sock) = UnixStream::pair().expect("socketpair");
        let (_peer, handed) = UnixStream::pair().expect("data pair");
        send_fd_over_socket(&sender_sock, handed.as_fd()).expect("send fd");

        // When it is received
        let received_fd = recv_fd_over_socket(&receiver_sock).expect("recv fd");

        // Then it would not survive into an exec'd child, on every platform
        // SAFETY: `F_GETFD` only reads the descriptor's flags.
        let flags = unsafe { libc::fcntl(received_fd.as_raw_fd(), libc::F_GETFD) };
        assert_ne!(flags, -1, "F_GETFD: {}", io::Error::last_os_error());
        assert_ne!(
            flags & libc::FD_CLOEXEC,
            0,
            "the received descriptor is close-on-exec"
        );
    }
}
