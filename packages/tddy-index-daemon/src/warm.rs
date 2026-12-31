//! What `Warm` waits for, and what it says while it waits.
//!
//! `ready` means the root's crate graph is loaded and queryable and, where rust-analyzer serves the
//! root, that its symbols have been searched, so the first reference search does not pay for it. A
//! live server is not enough: a real three-crate workspace warmed in 0.34s and then paid 2.1s on
//! its first `Anchors`. A loaded graph is not enough either: rust-analyzer is started with cache
//! priming off ([`tddy_lsp::rust_analyzer_settings`]), so it computes each crate's definitions on
//! first use, which on this repository made the first reference search take 115 s. The warm's own
//! symbol search computes them.
//!
//! A warm is "start the root's server, follow the root until its graph is loaded, then search its
//! symbols": the progress it forwards is the root's own ([`crate::graph::GraphLoad`], folded from
//! the server's first notification), so a warm joining a load already under way names every phase
//! running rather than reports whose `begin` it never saw.
//!
//! Four things end this task, and nothing else may: the graph loading and its symbols being
//! searched, the server refusing that search, the server going away, and the caller hanging up. A
//! wait that cannot end is worse than one that ends badly.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_lsp::client::LspClient;
use tddy_lsp::{LanguageId, LspError};
use tddy_rpc::Status;
use tokio::sync::watch;

use crate::activity::Activity;
use crate::graph::RootProgress;
use crate::index::WorkspaceIndex;
use crate::operations::{event_stream, EventSender};
use crate::status::status_of_lsp;
use crate::watch_root::{next_change, reported, Gone};
use tddy_index_daemon_interface::proto::code_index::{IndexProgress, IndexState};
use tddy_index_daemon_interface::EventStream;

/// The symbol searches a warm sends rust-analyzer: the workspace's symbols (the empty query) and its
/// dependencies' (`*`). Neither names anything, so they mean the same in every workspace, and no one
/// query covers both. Answering them computes what a first reference search would otherwise stop to
/// compute. On this repository a first reference search took 63 s after the workspace search alone,
/// 56 s after the dependency search alone, and 47 s after both.
const THE_WARMING_SEARCHES: [&str; 2] = ["", "*"];

/// Load a workspace root's crate graph and report progress until a search of it is fast.
///
/// Idempotent, as the schema says: a root whose graph this process has already observed loaded is
/// not waited for again, because a server reports itself quiescent on the transition and never
/// again — a second warm that waited to be told would wait for ever. It does search again, which
/// the server answers from what it holds.
pub(crate) async fn serve_warm(
    index: &WorkspaceIndex,
    workspace_root: &str,
) -> Result<EventStream<IndexProgress>, Status> {
    let (activity, root) = Activity::arrived("warm", index, workspace_root).await?;
    let (events, stream) = event_stream();
    tokio::spawn(warm_root(index.clone(), root, events, activity));
    Ok(stream)
}

/// Start `root`'s server and report its progress into `events` until its graph is loaded, the
/// server goes away, or the caller leaves — and record which on `activity`.
async fn warm_root(
    index: WorkspaceIndex,
    root: PathBuf,
    events: EventSender<IndexProgress>,
    activity: Activity,
) {
    if events.send(Ok(loading(&root))).await.is_err() {
        activity.cancelled();
        return;
    }
    // The clients are held for the whole wait, which is what keeps the servers — and the progress
    // followed below — alive under this task rather than under whoever asked first.
    let clients = match servers_of_its_languages(&index, &root).await {
        Ok(clients) => clients,
        Err(refusal) => return refuse(&activity, &events, refusal).await,
    };
    // Attached when a server was reached, from that moment. Absent only if no
    // server was ever reached for this root, which the arm above has already refused.
    let Some(graph) = index.graph_load_of(&root).await else {
        let refusal = Status::internal(format!(
            "no crate-graph watcher is attached to `{}`, so nothing can say whether its graph \
             is loaded",
            root.display()
        ));
        return refuse(&activity, &events, refusal).await;
    };
    let loaded = match forward_until_loaded(graph.progress(), &events).await {
        Ok(progress) => search_its_symbols(&root, &clients, &events, progress).await,
        Err(gone) => Err(gone.into()),
    };
    match loaded {
        Ok(progress) => {
            let _ = events.send(Ok(ready(&root, &progress))).await;
            activity.answered();
        }
        Err(Unwarmed::ServerGone) => {
            refuse(&activity, &events, gone_before_loaded(&root, &clients)).await;
        }
        Err(Unwarmed::SearchFailed(refusal)) => refuse(&activity, &events, refusal).await,
        Err(Unwarmed::CallerGone) => activity.cancelled(),
    }
}

/// The refusal of a warm whose server went away during the load, saying how it ended.
fn gone_before_loaded(root: &Path, clients: &[(LanguageId, Arc<LspClient>)]) -> Status {
    let how = clients
        .iter()
        .find_map(|(_, client)| client.how_it_ended())
        .map(|how| format!(": {how}"))
        .unwrap_or_default();
    Status::unavailable(format!(
        "the language server holding `{}` went away before its crate graph was loaded{how}",
        root.display()
    ))
}

/// Why a warm ended without the root being warm.
enum Unwarmed {
    ServerGone,
    CallerGone,
    /// A symbol search was not answered, with what says why.
    SearchFailed(Status),
}

impl From<Gone> for Unwarmed {
    fn from(gone: Gone) -> Self {
        match gone {
            Gone::Server => Self::ServerGone,
            Gone::Caller => Self::CallerGone,
        }
    }
}

/// Search the symbols of a loaded root on its rust-analyzer, so that the first reference search
/// does not compute what answering takes. Each search is bounded by the client's request limit
/// ([`crate::index`]), and either one failing fails the warm. A root no rust-analyzer serves has
/// nothing to search. Returns `progress`, the root's progress when its graph was loaded.
async fn search_its_symbols(
    root: &Path,
    clients: &[(LanguageId, Arc<LspClient>)],
    events: &EventSender<IndexProgress>,
    progress: RootProgress,
) -> Result<RootProgress, Unwarmed> {
    let Some((_, rust_analyzer)) = clients
        .iter()
        .find(|(language, _)| *language == LanguageId::RUST)
    else {
        return Ok(progress);
    };
    if events.send(Ok(searching(root, &progress))).await.is_err() {
        return Err(Unwarmed::CallerGone);
    }
    for query in THE_WARMING_SEARCHES {
        tokio::select! {
            found = rust_analyzer.workspace_symbols(query) => {
                found.map_err(|failure| Unwarmed::SearchFailed(unsearched(root, query, &failure)))?;
            }
            () = events.closed() => return Err(Unwarmed::CallerGone),
        }
    }
    Ok(progress)
}

/// The refusal of a warm whose symbol search for `query` was not answered: the failure's own status,
/// naming the search.
fn unsearched(root: &Path, query: &str, failure: &LspError) -> Status {
    let refusal = status_of_lsp(failure);
    Status {
        message: format!(
            "`{}` is not warm: its symbol search `{query}` was not answered: {}",
            root.display(),
            refusal.message
        ),
        ..refusal
    }
}

/// Reach the server of every language `root` is served in ([`crate::languages_served_at`]):
/// rust-analyzer alone for a Rust workspace, an extension-only tree's own languages otherwise. A
/// root holding nothing this host serves is refused, and starts no server.
async fn servers_of_its_languages(
    index: &WorkspaceIndex,
    root: &Path,
) -> Result<Vec<(LanguageId, Arc<LspClient>)>, Status> {
    let supports = index.supports();
    let walked = root.to_path_buf();
    let fs = index.fs_arc();
    // The walk reads the whole tree of a root that is not a Rust workspace, so it runs off the
    // async runtime.
    let languages = tokio::task::spawn_blocking(move || {
        crate::languages_served_at(&*fs, &walked, Some(&supports))
    })
    .await
    .map_err(|failure| Status::internal(format!("the walk of the tree failed: {failure}")))?;
    if languages.is_empty() {
        return Err(Status::failed_precondition(format!(
            "`{}` holds no code a language server here serves: it has no Cargo.toml and no \
             MODULE.bazel using rules_rust, and no file of an installed language with a server",
            root.display()
        )));
    }
    let mut clients = Vec::with_capacity(languages.len());
    for language in &languages {
        let route = index.route_to(language)?;
        let client = index.client_for_route(root, &route).await?.client;
        clients.push((language.clone(), client));
    }
    Ok(clients)
}

/// End a warm with `refusal`: recorded on `activity`, and sent to the caller if it is still there.
async fn refuse(activity: &Activity, events: &EventSender<IndexProgress>, refusal: Status) {
    activity.refused(&refusal);
    let _ = events.send(Err(refusal)).await;
}

/// Forward every change of the root's progress into `events` until its graph is loaded — the
/// root's progress at that moment — or until the server or the caller is gone.
async fn forward_until_loaded(
    mut progress: watch::Receiver<RootProgress>,
    events: &EventSender<IndexProgress>,
) -> Result<RootProgress, Gone> {
    loop {
        let now = progress.borrow_and_update().clone();
        if now.loaded {
            return Ok(now);
        }
        if events.send(Ok(reported(&now))).await.is_err() {
            return Err(Gone::Caller);
        }
        next_change(&mut progress, events).await?;
    }
}

/// The first message of a warm: the root whose graph is about to be loaded.
fn loading(root: &Path) -> IndexProgress {
    IndexProgress {
        line: format!("loading the crate graph at {}", root.display()),
        state: IndexState::Loading as i32,
        ..IndexProgress::default()
    }
}

/// What a warm says while the loaded graph's symbols are searched.
fn searching(root: &Path, progress: &RootProgress) -> IndexProgress {
    IndexProgress {
        line: format!(
            "the crate graph at {} is loaded; searching its symbols so that the first reference \
             search is fast",
            root.display()
        ),
        ..reported(progress)
    }
}

/// The last message of a warm: the graph is loaded, queryable and searched.
fn ready(root: &Path, progress: &RootProgress) -> IndexProgress {
    IndexProgress {
        line: format!("{} is served from a warm index", root.display()),
        ready: true,
        ..reported(progress)
    }
}
