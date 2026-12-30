//! What a caller of `tddy-spawn` holds to run something as another OS user: the two ports
//! ([`user_processes::UserProcesses`], [`user_shells::UserShells`]) and the values a run yields.
//!
//! Which backend runs a program — this process, the forked worker or `tddy-supervisor` — stays in
//! `tddy-spawn`, which implements the ports.

pub mod user_processes;
pub mod user_shells;
