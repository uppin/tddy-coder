//! ssh's `SSH_ASKPASS` helper for a key the daemon loads.
//!
//! `ssh-add` runs it with its question as the only argument and reads the answer from stdout. The
//! key loader has already written the passphrase to the helper's stdin — that is the only place it
//! travels — so the helper prints the one line it reads, and relays ssh's question to stderr, where
//! the loader reads why a load failed. It asks nobody and opens no connection.
//!
//! `#key-unlock` 1/7: this used to relay the question to the daemon over the loopback askpass
//! route; the route is gone and the loader owns the passphrase.

use std::io::{BufRead, Write};
use std::process::ExitCode;

fn run() -> Result<(), String> {
    // ssh's question — never a secret — goes to stderr, where the loader reads what a failed load
    // was asked about.
    if let Some(question) = std::env::args().nth(1) {
        eprintln!("{question}");
    }
    let mut line = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|e| format!("tddy-askpass: reading the passphrase from stdin: {e}"))?;
    if !line.ends_with('\n') {
        line.push('\n');
    }
    // The one line for `ssh-add`, exactly as it was written.
    let mut out = std::io::stdout().lock();
    out.write_all(line.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|e| format!("tddy-askpass: could not write the answer to stdout: {e}"))
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
