//! PTY allocation and `SCM_RIGHTS` file-descriptor handover for `SpawnPty` (`#supervised-rpi5 5/5`).

use std::io;
use std::os::fd::{BorrowedFd, OwnedFd};
use std::os::unix::net::UnixStream;

/// Send one file descriptor (`fd`) across a connected Unix domain stream socket using `SCM_RIGHTS`.
pub fn send_fd_over_socket(stream: &UnixStream, fd: BorrowedFd<'_>) -> io::Result<()> {
    // TODO(supervised-pty-spawn): implement `sendmsg` with a 1-byte dummy payload and `SCM_RIGHTS`
    // control message carrying `fd.as_raw_fd()`.
    let _ = (stream, fd);
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "SCM_RIGHTS send_fd_over_socket not implemented",
    ))
}

/// Receive one file descriptor across a connected Unix domain stream socket using `SCM_RIGHTS`.
pub fn recv_fd_over_socket(stream: &UnixStream) -> io::Result<OwnedFd> {
    // TODO(supervised-pty-spawn): implement `recvmsg` with `MSG_CMSG_CLOEXEC` extracting one
    // `SCM_RIGHTS` descriptor into `OwnedFd`.
    let _ = stream;
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "SCM_RIGHTS recv_fd_over_socket not implemented",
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
}
