//! What a caller of `tddy-spawn` holds to run something as another OS user: the three ports
//! ([`user_processes::UserProcesses`], [`user_shells::UserShells`],
//! [`user_terminals::UserTerminals`]) and the values a run yields.
//!
//! Which backend runs a program — this process, the forked worker or `tddy-supervisor` — stays in
//! `tddy-spawn`, which implements the ports.

pub mod user_processes;
pub mod user_shells;
#[cfg(unix)]
pub mod user_terminals;
