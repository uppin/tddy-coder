//! A terminal attached to the program, and the screen its output draws.

use std::time::Duration;

use tokio::sync::mpsc;
use tokio::time::{timeout, timeout_at, Instant};

use tddy_e2e_screen::{encode_resize, ScreenParser};
use tddy_e2e_wire::terminal::{TerminalInput, TerminalOutput};

/// How long the screen may take to show what a test waits for.
const WAIT: Duration = Duration::from_secs(20);
/// The size the program assumes until its client says otherwise.
pub(crate) const ROWS: u16 = 24;
pub(crate) const COLS: u16 = 80;

/// A key a person presses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Enter,
    Down,
}

impl Key {
    fn bytes(self) -> &'static [u8] {
        match self {
            Key::Enter => b"\r",
            Key::Down => b"\x1b[B",
        }
    }
}

/// One frame the program sent, and the screen once it was drawn.
#[derive(Debug, Clone)]
pub struct Frame {
    pub output: TerminalOutput,
    pub screen: String,
}

/// A terminal: what is typed goes to the program, what the program sends is drawn on the screen.
///
/// It is one `terminal.TerminalService/StreamTerminalIO` call, or the program's own terminal, whose output comes in the
/// same frames without offsets and snapshots. The screen changes only while a method reads frames. Dropping the terminal
/// detaches it.
pub struct Terminal {
    input: mpsc::Sender<TerminalInput>,
    output: mpsc::UnboundedReceiver<Result<TerminalOutput, String>>,
    screen: ScreenParser,
    opened: bool,
}

impl Terminal {
    /// Reads `stream` from now on, whether or not a test waits for a frame: a program whose output nobody reads stops
    /// taking input.
    pub(crate) fn over_grpc(
        input: mpsc::Sender<TerminalInput>,
        mut stream: tonic::Streaming<TerminalOutput>,
    ) -> Self {
        let (sink, output) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Some(item) = stream.message().await.transpose() {
                let failed = item.is_err();
                if sink
                    .send(item.map_err(|status| status.to_string()))
                    .is_err()
                    || failed
                {
                    return;
                }
            }
        });
        Self::new(input, output)
    }

    /// A terminal over a `terminal.TerminalService/StreamTerminalIO` call that another rig has made on its own transport.
    /// The call starts with its first message, so an empty one is sent.
    pub async fn attached(
        input: mpsc::Sender<TerminalInput>,
        output: mpsc::UnboundedReceiver<Result<TerminalOutput, String>>,
    ) -> Self {
        let mut terminal = Self::new(input, output);
        terminal.send(&[]).await;
        terminal
    }

    pub(crate) fn new(
        input: mpsc::Sender<TerminalInput>,
        output: mpsc::UnboundedReceiver<Result<TerminalOutput, String>>,
    ) -> Self {
        Self {
            input,
            output,
            screen: ScreenParser::new(ROWS, COLS),
            opened: false,
        }
    }

    /// Presses a key.
    pub async fn press(&mut self, key: Key) {
        self.send(key.bytes()).await;
    }

    /// Types a text, one byte a message, as a keyboard does.
    pub async fn type_text(&mut self, text: &str) {
        for byte in text.as_bytes() {
            self.send(&[*byte]).await;
        }
    }

    /// Resizes a client's terminal, tells the program, and returns once the program has repainted it.
    pub async fn resize(&mut self, rows: u16, cols: u16) {
        if !self.opened {
            self.next_frame().await;
        }
        self.screen.resize(rows, cols);
        self.send(&encode_resize(cols, rows)).await;
        while !self.next_frame().await.output.snapshot {}
    }

    /// Asks the program for a repaint of the whole screen.
    pub async fn request_snapshot(&mut self) {
        self.send_message(TerminalInput {
            request_snapshot: true,
            ..Default::default()
        })
        .await;
    }

    /// The screen as the frames read so far have drawn it.
    pub fn screen(&self) -> String {
        self.screen.contents()
    }

    /// The next frame. Panics with the screen when none arrives in time.
    pub async fn next_frame(&mut self) -> Frame {
        match timeout(WAIT, self.read_frame()).await {
            Ok(output) => self.drawn(output),
            Err(_) => panic!("no frame within {WAIT:?}; the screen:\n{}", self.screen()),
        }
    }

    /// Reads frames until the screen shows `text`, and returns the screen.
    pub async fn wait_for(&mut self, text: &str) -> String {
        self.wait_until(&format!("`{text}`"), |screen| screen.contains(text))
            .await
    }

    /// Reads frames until `shown` accepts the screen, and returns the screen. Panics with it, naming `what`, after a while.
    pub async fn wait_until(&mut self, what: &str, shown: impl Fn(&str) -> bool) -> String {
        let deadline = Instant::now() + WAIT;
        loop {
            let screen = self.screen();
            if shown(&screen) {
                return screen;
            }
            if timeout_at(deadline, self.read_frame()).await.is_err() {
                panic!("the screen did not show {what} within {WAIT:?}:\n{screen}");
            }
            // Draws all that has arrived before it looks again: a look costs as much as the screen is large.
            while let Ok(item) = self.output.try_recv() {
                self.draw(Some(item));
            }
        }
    }

    /// Every frame the program sends in the next `window`: for what must *not* happen, or how often something does.
    pub async fn frames_within(&mut self, window: Duration) -> Vec<Frame> {
        let deadline = Instant::now() + window;
        let mut frames = Vec::new();
        while let Ok(output) = timeout_at(deadline, self.read_frame()).await {
            frames.push(self.drawn(output));
        }
        frames
    }

    async fn read_frame(&mut self) -> TerminalOutput {
        let item = self.output.recv().await;
        self.draw(item)
    }

    fn draw(&mut self, item: Option<Result<TerminalOutput, String>>) -> TerminalOutput {
        let output = match item {
            Some(Ok(output)) => output,
            None => panic!("the program ended the call; the screen:\n{}", self.screen()),
            Some(Err(error)) => {
                panic!("the call failed: {error}; the screen:\n{}", self.screen())
            }
        };
        self.screen.feed(&output.data);
        self.opened = true;
        output
    }

    fn drawn(&self, output: TerminalOutput) -> Frame {
        Frame {
            output,
            screen: self.screen(),
        }
    }

    async fn send(&mut self, bytes: &[u8]) {
        self.send_message(TerminalInput {
            data: bytes.to_vec(),
            ..Default::default()
        })
        .await;
    }

    async fn send_message(&mut self, message: TerminalInput) {
        if self.input.send(message).await.is_err() {
            panic!("the call is closed: the input was not sent");
        }
    }
}
