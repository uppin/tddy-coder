//! The wasmtime configuration every engine of this crate is built from.
//!
//! wasmtime keeps one trap handler per process and asserts that every engine agrees on how guest
//! faults are handled, so the grammar loader and the extension host take their `Config` from here.

use wasmtime::Config;

/// A `Config` that handles guest faults with signal handlers on macOS, not Mach ports.
///
/// wasmtime 36's Mach-port exception handler thread aborts the whole process when a signal
/// interrupts its `mach_msg` receive (`mach_msg failed with 268451845` — `MACH_RCV_INTERRUPTED`).
/// A signal with a handler installed, such as the SIGCHLD of a reaped language-server child, is
/// offered to that thread whenever the thread that normally takes it is already inside a handler.
/// Signal handlers are what every other platform uses already; the option changes nothing off macOS.
/// What macOS loses is Mach-port forwarding of non-guest faults to foreign crash handlers
/// (breakpad); neither the daemon nor Tddy Desktop installs one.
pub fn engine_config() -> Config {
    let mut config = Config::new();
    config.macos_use_mach_ports(false);
    config
}
