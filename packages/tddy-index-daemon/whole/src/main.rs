//! The binary: two lifetimes over one implementation.
//!
//! With no transport argument it runs a single operation against the service trait **in process**
//! — prost structs in, prost structs out, no encode or decode — renders the result, and exits with
//! a status. With `--grpc`, `--grpc-uds` and/or `--stdio` it serves that same implementation and
//! stays alive. One code path, not two that must be kept in step.
//!
//! The two lifetimes differ in three things and nothing else: how long the process lives, who the
//! caller is, and what a result *means* — a command line turns a refusal into an exit status, where
//! a served client is handed the refusal and decides for itself. The operations themselves are
//! reached identically.
//!
//! This file is the process; [`cli`] is the shape of its arguments, [`serve`] the transports,
//! [`single_shot`] the in-process call, and [`render`] what an operator is told. They are modules
//! of the binary rather than of the library because none of them is something a *host* of this
//! service needs — a host registers `build_code_index_entry` and owns its own console.

mod cli;
mod ping;
mod render;
mod serve;
mod single_shot;

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use clap::Parser;
use tddy_code_restructuring::backends::rust::RustSupport;
use tddy_code_restructuring::spawn_record::JsonlSpawnRecord;
use tddy_index_daemon::{CodeIndexPorts, CodeIndexServiceImpl};
use tddy_lsp::{LspRegistry, SpawnObserver};
use tddy_task::TaskRegistry;

use crate::cli::{IndexDaemonArgs, Lifetime};

/// The target every line this binary logs carries.
///
/// One target for the whole binary, distinct from the library's own targets — `::activity` for the
/// journal of requests served, and `::index`, `::operations`, `::apply`, `::analyze` for what those
/// modules say about their internals — so a log policy can turn the process's own narration up or
/// down without touching what the service says about a request.
pub(crate) const MAIN: &str = "tddy_index_daemon::main";

/// The language server run when `--rust-analyzer` names none: looked up on this process's `PATH`.
const RUST_ANALYZER_ON_PATH: &str = "rust-analyzer";

/// How long a language server may sit unused before this process lets it go.
///
/// The service reaps on its own ticker ([`tddy_index_daemon::CodeIndexServiceImpl`]), every
/// `min(60 s, this)`, so a root abandoned mid-session does not hold a rust-analyzer for as long as
/// the process lives — and its next use loads it again.
const A_SERVER_MAY_SIT_UNUSED_FOR: Duration = Duration::from_secs(600);

#[tokio::main]
async fn main() -> ExitCode {
    let args = IndexDaemonArgs::parse();
    let serving_over_stdio = args.stdio;
    let log_file = args.log_file.clone();
    let spawn_record = args.spawn_record.clone();
    let rust_analyzer = args
        .rust_analyzer
        .as_ref()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|| RUST_ANALYZER_ON_PATH.to_string());

    // Before `init_tddy_logger`, because `log::set_logger` succeeds only once: under `--stdio` fd 1
    // carries RPC frames, and a logger configured to write there would corrupt every frame after
    // its first line. `tddy_log::default_log_config` does not produce a stdout logger today, so
    // this is a guard on the invariant rather than a repair of a known config — which is the point
    // of putting it where a future config path cannot get past it.
    let mut log_config = tddy_log::default_log_config(None, None);
    if serving_over_stdio {
        tddy_log::stdio_safety::enforce_stdio_safe_log_output(&mut log_config);
    }
    tddy_log::init_tddy_logger(std::sync::Arc::new(tddy_fs::DiskFs), log_config);

    // After the logger, so a file that cannot be created is reported on the stderr this process was
    // given rather than into the file it failed to open.
    if let Some(path) = &log_file {
        if let Err(failure) = send_stderr_to(path) {
            log::error!(target: MAIN, "{failure:#}");
            return ExitCode::FAILURE;
        }
    }

    let spawn_observer: Option<Arc<dyn SpawnObserver>> = match &spawn_record {
        Some(path) => match JsonlSpawnRecord::open_on(path, Arc::new(tddy_fs::DiskFs)) {
            Ok(record) => Some(Arc::new(record)),
            Err(failure) => {
                log::error!(target: MAIN, "--spawn-record: {failure}");
                return ExitCode::FAILURE;
            }
        },
        None => None,
    };

    let lifetime = match cli::lifetime_of(args) {
        Ok(lifetime) => lifetime,
        Err(refusal) => {
            log::error!(target: MAIN, "{refusal}");
            return ExitCode::FAILURE;
        }
    };

    match lifetime {
        // Wired by neither arm below, because it needs neither. Standing up an `LspRegistry` and a
        // service instance to answer "is something listening on this socket" would be a language
        // server's worth of setup for a question about a socket.
        Lifetime::Ping(socket) => ping::run(&socket).await,
        Lifetime::SingleShot(requested) => {
            // The task registry is the serving path's; a single-shot run holds the servers only
            // long enough to shut them down again.
            let Ok((_tasks, servers, service)) =
                wired(&rust_analyzer, spawn_observer).inspect_err(report_wiring_failure)
            else {
                return ExitCode::FAILURE;
            };
            let verdict = single_shot::run_once(service.as_ref(), requested).await;
            // A plan this run loaded or changed is written back before the process goes, as a
            // serving one does on shutdown: the run is over and nothing else will.
            let flushed = service.flush_plans().await;
            // The same cleanup a serving process does, for the same reason: this run may have
            // started a language server, and it is a child of this process either way.
            servers.shutdown_all().await;
            match flushed {
                Ok(()) => verdict.exit_code(),
                Err(failure) => {
                    log::error!(target: MAIN, "could not write every loaded plan back: {failure}");
                    ExitCode::FAILURE
                }
            }
        }
        Lifetime::Serve(transports) => {
            let Ok((tasks, servers, service)) =
                wired(&rust_analyzer, spawn_observer).inspect_err(report_wiring_failure)
            else {
                return ExitCode::FAILURE;
            };
            match serve::serve(
                transports,
                service,
                servers,
                tasks,
                std::sync::Arc::new(tddy_fs::DiskFs),
            )
            .await
            {
                Ok(()) => ExitCode::SUCCESS,
                Err(failure) => {
                    log::error!(target: MAIN, "{failure:#}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}

/// The task registry, the language-server registry and the service, wired as every lifetime that
/// serves the operations needs them.
///
/// One instance, whichever of the two lifetimes this is. Behind an `Arc` even for a single-shot
/// run, because the serving path needs the same handle in more than one place and a second
/// construction shape would be a second thing to keep in step.
///
/// The allow-list is built from the same registry the service routes by: the built-in Rust support
/// launching the configured program, then every installed language (`#reshape`
/// extension-language-server, R7). This
/// process cannot share `tddy-daemon`'s registry: the handshake is fixed at spawn, and the handshake
/// is what this process's server needs to answer code actions and count columns the way it does.
fn wired(
    rust_analyzer: &str,
    spawn_observer: Option<Arc<dyn SpawnObserver>>,
) -> anyhow::Result<(TaskRegistry, LspRegistry, Arc<CodeIndexServiceImpl>)> {
    let tddy_zed_extensions::HostLanguages {
        supports,
        extensions,
    } = installed_languages(rust_analyzer)?;
    let tasks = TaskRegistry::new();
    let registry = LspRegistry::new(
        supports.allow_list(),
        Arc::new(tasks.clone()),
        A_SERVER_MAY_SIT_UNUSED_FOR,
    );
    let servers = match spawn_observer {
        Some(observer) => registry.with_spawn_observer(observer),
        None => registry,
    };
    let service = Arc::new(
        CodeIndexServiceImpl::with_supports(
            CodeIndexPorts {
                servers: servers.clone(),
                wait_heartbeat: tddy_code_restructuring::backends::rust::WAIT_HEARTBEAT,
                fs: std::sync::Arc::new(tddy_fs::DiskFs),
                analysis: std::sync::Arc::new(tddy_code_analysis::WarmCodeAnalysis::new(
                    std::sync::Arc::new(tddy_fs::DiskFs),
                )),
                // The git every restructure this daemon applies: resolved once here, at the
                // program's entry point (`TDDY_GIT_BIN` when set, else `git` on `PATH`).
                git: tddy_git_exec::resolved_git_program()
                    .expect("resolve the git the daemon applies restructures with"),
            },
            Arc::new(supports),
        )
        .with_verified_languages(Arc::new(tddy_zed_extensions::VerifiedExtensions(
            extensions,
        ))),
    );
    Ok((tasks, servers, service))
}

/// Why [`wired`] could not stand the service up — the installed extensions did not load — said once
/// before the process exits.
fn report_wiring_failure(failure: &anyhow::Error) {
    log::error!(target: MAIN, "installed extensions: {failure:#}");
}

/// Point this process's stderr at `path`.
///
/// fd 2 rather than the logger's destination, and deliberately so: redirecting the descriptor sends
/// *everything* that reaches stderr to the file — the log, a panic message, and any line a
/// dependency writes there without going through `log` — through a single writer, where pointing
/// the logger at the file as well would give the same file two independent offsets.
#[cfg(unix)]
fn send_stderr_to(path: &std::path::Path) -> anyhow::Result<()> {
    use anyhow::Context;
    use std::os::unix::io::AsRawFd;

    tddy_log::stdio_safety::redirect_fd_to_file(std::io::stderr().as_raw_fd(), path)
        .with_context(|| format!("send this process's stderr to {}", path.display()))
}

/// Refused rather than ignored: an operator who asked for a log file and silently did not get one
/// would read an empty file as a quiet process.
#[cfg(not(unix))]
fn send_stderr_to(path: &std::path::Path) -> anyhow::Result<()> {
    anyhow::bail!(
        "--log-file {} cannot be honoured on this platform: redirecting a file descriptor is a \
         unix operation",
        path.display()
    )
}

/// The languages this process routes: the built-in Rust support launching `rust_analyzer`, then
/// every installed Zed extension's (see [`tddy_zed_extensions::host_supports_launching`]), each
/// grammar that does not load logged once, by name. The cold CLI registers the same through
/// `tddy-tools`, which is what keeps the two answering the same anchors.
fn installed_languages(rust_analyzer: &str) -> anyhow::Result<tddy_zed_extensions::HostLanguages> {
    let fs: std::sync::Arc<dyn tddy_fs::Fs> = std::sync::Arc::new(tddy_fs::DiskFs);
    tddy_zed_extensions::host_languages_launching(
        std::sync::Arc::clone(&fs),
        RustSupport::launching(rust_analyzer, fs),
    )
}
