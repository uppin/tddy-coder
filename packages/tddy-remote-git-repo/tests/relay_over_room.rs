//! The git relay pipes stdio through a room duplex — see `packages/tddy-room-client/docs/room-client.md`.

use std::io::{Cursor, Read};

use pretty_assertions::assert_eq;
use prost::Message as _;
use tddy_remote_git_repo::relay::{relay_over_duplex, RelayError};
use tddy_room_client::in_memory::{a_session_with_one_duplex, DuplexPeer};
use tddy_service_interface::proto::remote_git::{GitClientFrame, GitOpen, GitServerFrame};
use tokio::sync::oneshot;

const SERVICE: &str = "remote_git.RemoteGitService";
const METHOD: &str = "Serve";

fn the_open_frame() -> GitOpen {
    GitOpen {
        session_token: "a-token".to_string(),
        project_ref: "my-app".to_string(),
        verb: "git-upload-pack".to_string(),
    }
}

/// The remote service: reads what the relay sends until its stdin ends, then answers with `replies`.
/// Returns what it read.
async fn the_remote_service_answering_once_stdin_ends(
    mut peer: DuplexPeer,
    replies: Vec<GitServerFrame>,
) -> Vec<GitClientFrame> {
    let mut received = Vec::new();
    while let Some(bytes) = peer.from_client.recv().await {
        let frame = GitClientFrame::decode(&bytes[..]).expect("the relay sends git frames");
        let stdin_ended = frame.stdin_eof;
        received.push(frame);
        if stdin_ended {
            break;
        }
    }
    for reply in replies {
        peer.to_client
            .send(Ok(reply.encode_to_vec()))
            .await
            .expect("the relay is still listening");
    }
    received
}

#[tokio::test]
async fn the_relay_pipes_stdio_through_a_duplex_to_the_remote_git_service() {
    // Given a duplex to the remote git service, which answers with pack bytes, a warning and an exit
    // status once it has seen the relay's stdin end
    let (session, peer) = a_session_with_one_duplex();
    let duplex = session.open_duplex(SERVICE, METHOD).expect("one duplex");
    let remote = the_remote_service_answering_once_stdin_ends(
        peer,
        vec![
            GitServerFrame {
                stdout: b"PACK".to_vec(),
                ..Default::default()
            },
            GitServerFrame {
                stderr: b"warning: x".to_vec(),
                ..Default::default()
            },
            GitServerFrame {
                done: true,
                exit_code: 7,
                ..Default::default()
            },
        ],
    );
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();

    // When the relay runs with `want abc` on its stdin
    let (exit, received) = tokio::join!(
        relay_over_duplex(
            duplex,
            the_open_frame(),
            "daemon-host",
            Cursor::new(b"want abc\n".to_vec()),
            &mut stdout,
            &mut stderr,
        ),
        remote,
    );

    // Then the remote saw the open frame, the stdin bytes and the end of stdin, in that order
    assert_eq!(
        received,
        vec![
            GitClientFrame {
                open: Some(the_open_frame()),
                ..Default::default()
            },
            GitClientFrame {
                stdin: b"want abc\n".to_vec(),
                ..Default::default()
            },
            GitClientFrame {
                stdin_eof: true,
                ..Default::default()
            },
        ]
    );
    // And the remote's output reached stdout and stderr, and its exit status is the relay's
    assert_eq!(
        (exit, stdout, stderr),
        (Ok(7), b"PACK".to_vec(), b"warning: x".to_vec())
    );
}

#[tokio::test]
async fn a_remote_that_ends_the_stream_without_an_exit_status_is_reported() {
    // Given a duplex whose far end goes away without a final frame
    let (session, peer) = a_session_with_one_duplex();
    let duplex = session.open_duplex(SERVICE, METHOD).expect("one duplex");
    drop(peer.to_client);

    // When the relay runs
    let outcome = relay_over_duplex(
        duplex,
        the_open_frame(),
        "daemon-host",
        Cursor::new(Vec::new()),
        Vec::new(),
        Vec::new(),
    )
    .await;

    // Then no exit status is invented
    assert_eq!(outcome, Err(RelayError::StreamEndedWithoutExitStatus));
}

/// git's stdin after the remote has finished: it says nothing until `remote_has_finished`, and then
/// more than the relay can hold unsent.
///
/// The relay holds four chunks read from it. A read after the fifth chunk is therefore a relay that
/// has taken one and tried to send it, which is what `relay_has_sent` then says.
struct StdinAfterTheRemoteFinished {
    remote_has_finished: Option<std::sync::mpsc::Receiver<()>>,
    chunks_read: usize,
    relay_has_sent: Option<oneshot::Sender<()>>,
}

impl Read for StdinAfterTheRemoteFinished {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if let Some(finished) = self.remote_has_finished.take() {
            finished.recv().expect("the remote finishes");
        }
        if self.chunks_read == 5 {
            if let Some(sent) = self.relay_has_sent.take() {
                let _ = sent.send(());
            }
            return Ok(0);
        }
        self.chunks_read += 1;
        buf[0] = b'x';
        Ok(1)
    }
}

#[tokio::test]
async fn an_exit_status_is_read_though_the_stream_ended_before_the_last_stdin_was_sent() {
    // Given a remote that takes no frame after the open one, and whose exit status is read only after
    // the relay has tried to send it more
    let (session, mut peer) = a_session_with_one_duplex();
    let duplex = session.open_duplex(SERVICE, METHOD).expect("one duplex");
    let (finished, remote_has_finished) = std::sync::mpsc::channel();
    let (relay_has_sent, sent) = oneshot::channel();
    let stdin = StdinAfterTheRemoteFinished {
        remote_has_finished: Some(remote_has_finished),
        chunks_read: 0,
        relay_has_sent: Some(relay_has_sent),
    };
    let remote = async move {
        peer.from_client.recv().await.expect("the open frame");
        drop(peer.from_client);
        finished.send(()).expect("git's stdin is waiting");
        // An error is a relay that gave up, which its own outcome tells.
        let _ = sent.await;
        let last = GitServerFrame {
            done: true,
            exit_code: 7,
            ..Default::default()
        };
        let _ = peer.to_client.send(Ok(last.encode_to_vec())).await;
    };

    // When the relay runs
    let (exit, ()) = tokio::join!(
        relay_over_duplex(
            duplex,
            the_open_frame(),
            "daemon-host",
            stdin,
            Vec::new(),
            Vec::new(),
        ),
        remote,
    );

    // Then the remote's exit status is the relay's
    assert_eq!(exit, Ok(7));
}

#[tokio::test]
async fn a_stream_that_could_not_be_sent_on_is_reported_with_the_reason_it_gave() {
    // Given a stream that has failed before the relay sends its first frame
    let (session, peer) = a_session_with_one_duplex();
    let duplex = session.open_duplex(SERVICE, METHOD).expect("one duplex");
    peer.fail("the room is gone").await;

    // When the relay runs
    let outcome = relay_over_duplex(
        duplex,
        the_open_frame(),
        "daemon-host",
        Cursor::new(Vec::new()),
        Vec::new(),
        Vec::new(),
    )
    .await;

    // Then the reason is the stream's own, not that it is closed
    assert_eq!(
        outcome,
        Err(RelayError::Rejected {
            code: "UNAVAILABLE".to_string(),
            message: "the room is gone".to_string(),
        })
    );
}
