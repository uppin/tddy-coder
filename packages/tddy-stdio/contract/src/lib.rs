//! The port a caller hands to whoever talks RPC over one duplex byte channel: a Unix socket, a pipe
//! pair, this process's own stdin and stdout.
//!
//! Only types and the port trait live here. The framed endpoint that implements it is `tddy-stdio`.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};

use tddy_rpc::{RequestTransport, RpcClientTransport, RpcService, Status};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{mpsc, oneshot};

/// The read half of a channel, boxed so the port stays object safe.
pub type Reader = Box<dyn AsyncRead + Unpin + Send>;

/// The write half of a channel.
pub type Writer = Box<dyn AsyncWrite + Unpin + Send>;

/// The read, dispatch and write loop of one open channel. Nothing moves until it is polled; it
/// completes once the channel closes (end of input or a write failure).
pub type ConnectionRun = Pin<Box<dyn Future<Output = ()> + Send>>;

/// The sending half of an incremental bidirectional stream.
#[async_trait::async_trait]
pub trait BidiSender: Send {
    /// Send one message; `end_of_stream` marks the last one.
    async fn send(&mut self, request: Vec<u8>, end_of_stream: bool) -> Result<(), Status>;
}

/// An incremental bidirectional stream: the sender, and the peer's answers as they arrive.
pub type BidiStream<'a> = (
    Box<dyn BidiSender + 'a>,
    mpsc::Receiver<Result<Vec<u8>, Status>>,
);

/// A client over one channel: every call of [`RpcClientTransport`], and a bidirectional stream fed
/// one message at a time.
pub trait StdioClient: RpcClientTransport {
    fn start_bidi_stream(&self, service: &str, method: &str) -> Result<BidiStream<'_>, Status>;
}

/// One open channel.
pub struct StdioConnection {
    /// Calls into the peer.
    pub client: Arc<dyn StdioClient>,
    /// The loop the caller has to run, usually on a task of its own.
    pub run: ConnectionRun,
    /// Fires once `run` has started its write and read loops, before the first frame.
    pub started: oneshot::Receiver<()>,
}

/// Hosts a service for the peer of a duplex byte channel and hands back a client for calling it.
pub trait StdioFraming: fmt::Debug + Send + Sync {
    /// `transport` names what the channel is, and every request hosted over it is stamped with it:
    /// whoever opened the channel knows, the framing cannot tell.
    fn open(
        &self,
        reader: Reader,
        writer: Writer,
        service: Arc<dyn RpcService>,
        transport: RequestTransport,
    ) -> StdioConnection;
}

/// The port as the value a caller passes down.
pub type Framing = Arc<dyn StdioFraming>;

/// Where code reached through free functions finds the framing its binary chose: a crate holds one
/// in a `static`, the binary installs into it once, and every later channel is opened with it.
#[derive(Debug, Default)]
pub struct FramingSlot(OnceLock<Framing>);

impl FramingSlot {
    /// An empty slot.
    pub const fn new() -> Self {
        Self(OnceLock::new())
    }

    /// Fill the slot. A second install is refused, and the first framing stays.
    pub fn install(&self, framing: Framing) -> Result<(), StdioFramingAlreadyInstalled> {
        self.0
            .set(framing)
            .map_err(|_| StdioFramingAlreadyInstalled)
    }

    /// The installed framing.
    pub fn get(&self) -> Result<Framing, NoStdioFraming> {
        self.0.get().cloned().ok_or(NoStdioFraming)
    }
}

/// A stdio framing was already installed in this slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StdioFramingAlreadyInstalled;

impl fmt::Display for StdioFramingAlreadyInstalled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a stdio framing is already installed in this process")
    }
}

impl std::error::Error for StdioFramingAlreadyInstalled {}

/// No binary has installed a stdio framing in this process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoStdioFraming;

impl fmt::Display for NoStdioFraming {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "no stdio framing is installed in this process (the binary calls \
             install_stdio_framing at startup)"
        )
    }
}

impl std::error::Error for NoStdioFraming {}
