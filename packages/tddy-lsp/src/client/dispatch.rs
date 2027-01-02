//! Reading the server's stdout: one framed message at a time, routed to whatever is waiting for
//! it — a pending request, the diagnostics cache, the notification sink, or a reply the server is
//! blocked on.

use std::sync::Arc;

use bytes::Bytes;
use serde_json::{json, Value};
use tokio::sync::{mpsc, oneshot};

use super::commands::{apply_edit_answer, ApplyEditCapture};
use super::parse::parse_diagnostics;
use super::reconfigure::Configuration;
use super::{DiagnosticsCache, Notifications, Pending, Response, ResponseError};
use crate::protocol::{encode_message, FrameReader};

/// Where [`read_loop`] routes what the server sends: the client's pending requests, its
/// diagnostics cache and notification sink, the channel replies go back on, the settings a
/// `workspace/configuration` request is answered from, and the capture a `workspace/applyEdit`
/// request is answered into while a command runs.
pub(super) struct Routes {
    pub(super) pending: Pending,
    pub(super) diagnostics: DiagnosticsCache,
    pub(super) notifications: Notifications,
    pub(super) stdin: mpsc::UnboundedSender<Bytes>,
    pub(super) configuration: Arc<Configuration>,
    pub(super) apply_edits: ApplyEditCapture,
}

/// Drain the server's stdout: correlate responses to pending requests and cache
/// `publishDiagnostics` notifications, until the server has gone. Then every request in flight fails
/// and the notification streams end.
///
/// `stdout` holds every byte the server wrote. A piece missing from it would take more than itself:
/// what follows would no longer start at a message, and no later answer would be recognised.
pub(super) async fn read_loop(
    mut stdout: mpsc::Receiver<Bytes>,
    mut ended: oneshot::Receiver<String>,
    routes: Routes,
) {
    let mut frames = FrameReader::new();
    // Once the output has ended, the host is about to say how the server did.
    let mut reading = true;
    let how = loop {
        tokio::select! {
            // What the server wrote before it went is routed first: an answer it managed to send is
            // still the answer.
            biased;
            chunk = stdout.recv(), if reading => match chunk {
                Some(bytes) => {
                    frames.push(&bytes);
                    while let Some(message) = frames.next_message() {
                        route(&message, &routes);
                    }
                }
                None => reading = false,
            },
            // An error is the client having been dropped, which leaves nobody to tell anything.
            how = &mut ended => break how.unwrap_or_default(),
        }
    };
    {
        let mut in_flight = routes.pending.lock().unwrap();
        in_flight.ended = Some(how);
        in_flight.waiting.clear();
    }
    // Last, so that a subscriber told its stream has ended finds how the server ended.
    routes.notifications.close();
}

/// Answer what the server asks of this client, and hand everything else to [`dispatch`].
fn route(message: &Value, routes: &Routes) {
    if let Some(reply) = configuration_reply(message, || routes.configuration.settings()) {
        let _ = routes.stdin.send(Bytes::from(encode_message(&reply)));
        // After the reply is queued: whoever waits for this may write its next request.
        routes.configuration.note_answered();
        return;
    }
    if let Some(reply) = apply_edit_reply(message, &routes.apply_edits) {
        let _ = routes.stdin.send(Bytes::from(encode_message(&reply)));
        return;
    }
    let Routes {
        pending,
        diagnostics,
        notifications,
        stdin,
        ..
    } = routes;
    dispatch(message, pending, diagnostics, notifications, stdin);
}

/// Route one incoming message to a pending request, the diagnostics cache, or (for a
/// server→client request) an acknowledgement reply.
fn dispatch(
    message: &Value,
    pending: &Pending,
    diagnostics: &DiagnosticsCache,
    notifications: &Notifications,
    stdin: &mpsc::UnboundedSender<Bytes>,
) {
    // Notifications and server-to-client requests carry a `method`.
    if let Some(method) = message.get("method").and_then(Value::as_str) {
        if method == "textDocument/publishDiagnostics" {
            if let Some(params) = message.get("params") {
                let uri = params
                    .get("uri")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                diagnostics
                    .lock()
                    .unwrap()
                    .insert(uri, parse_diagnostics(params.get("diagnostics")));
            }
            return;
        }
        // A `method` with an `id` is a server→client request (e.g. rust-analyzer's
        // `client/registerCapability`, `window/workDoneProgress/create`,
        // `workspace/configuration`). It expects a response — acknowledge it minimally so
        // the server does not stall waiting on us.
        if let Some(id) = message.get("id").cloned() {
            let reply = server_request_reply(method, message.get("params"), id);
            let _ = stdin.send(Bytes::from(encode_message(&reply)));
            return;
        }
        // A notification this client does not consume itself. Kept rather than dropped: during a
        // load that answers no requests, `$/progress` is the only account of what the server is
        // doing, and `experimental/serverStatus` the only signal that it has finished.
        notifications.record(message.clone());
        return;
    }

    // Otherwise it is a response to one of our requests. A JSON-RPC response carries either
    // a `result` or an `error`, never both — reading `result` alone and defaulting to null
    // turned every server error into a successful empty answer.
    if let Some(id) = message.get("id").and_then(Value::as_i64) {
        if let Some(tx) = pending.lock().unwrap().waiting.remove(&id) {
            let _ = tx.send(response_payload(message));
        }
    }
}

/// The reply to a `workspace/configuration` request, answered from the launch's settings; `None` for
/// any other message, which [`dispatch`] handles.
///
/// `settings` is called only for such a request: a Bazel workspace's are megabytes, and a copy of
/// them for every message would leave the client far behind a server that reports its progress.
fn configuration_reply(message: &Value, settings: impl FnOnce() -> Value) -> Option<Value> {
    let method = message.get("method").and_then(Value::as_str)?;
    let id = message.get("id").cloned()?;
    (method == "workspace/configuration").then(|| {
        let result = configuration_answer(&settings(), message.get("params"));
        json!({ "jsonrpc": "2.0", "id": id, "result": result })
    })
}

/// The reply to a `workspace/applyEdit` request: captured and answered applied while a command runs,
/// `null` otherwise; `None` for any other message, which [`dispatch`] handles.
fn apply_edit_reply(message: &Value, capture: &ApplyEditCapture) -> Option<Value> {
    let method = message.get("method").and_then(Value::as_str)?;
    let id = message.get("id").cloned()?;
    (method == "workspace/applyEdit").then(|| {
        let result = apply_edit_answer(capture, message.get("params"));
        json!({ "jsonrpc": "2.0", "id": id, "result": result })
    })
}

/// Split a response into its `result` or its `error`.
fn response_payload(message: &Value) -> Response {
    if let Some(error) = message.get("error") {
        return Err(ResponseError {
            code: error.get("code").and_then(Value::as_i64).unwrap_or(0),
            message: error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        });
    }
    Ok(message.get("result").cloned().unwrap_or(Value::Null))
}

/// Build the response to a server→client request. `workspace/configuration` expects an
/// array with one entry per requested item (null each here; [`read_loop`] answers it from the
/// launch's settings before it reaches this); every other request is acknowledged with a
/// `null` result (sufficient for `registerCapability` / `workDoneProgress/create`).
fn server_request_reply(method: &str, params: Option<&Value>, id: Value) -> Value {
    let result = match method {
        "workspace/configuration" => configuration_answer(&Value::Null, params),
        _ => Value::Null,
    };
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

/// The answer to a `workspace/configuration` request, from the launch's settings: one entry per
/// requested item, each the value at the item's dot-separated `section` path in `settings`, the
/// whole of `settings` for an item that names no section, and null where the path is absent
/// (`#reshape` extension-language-server, R4).
///
/// With `settings` null this is one null per item — what [`server_request_reply`] answers today,
/// and what Rust's launch keeps getting.
pub(super) fn configuration_answer(settings: &Value, params: Option<&Value>) -> Value {
    let items = params
        .and_then(|params| params.get("items"))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    Value::Array(
        items
            .iter()
            .map(|item| match item.get("section").and_then(Value::as_str) {
                Some(section) => section
                    .split('.')
                    .try_fold(settings, |value, key| value.get(key))
                    .cloned()
                    .unwrap_or(Value::Null),
                None => settings.clone(),
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::super::notifications::{NotificationSink, NOTIFICATION_BACKLOG};
    use super::*;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use tokio::sync::oneshot;

    /// During a load that answers no requests, `$/progress` is the only account of what the
    /// server is doing. Dropping it left the wait silent and left a timeout unable to say where
    /// the server had got to.
    #[test]
    fn keeps_a_progress_notification_for_a_caller_to_drain() {
        // Given a client with nothing drained yet
        let pending = Pending::default();
        let diagnostics: DiagnosticsCache = Arc::new(Mutex::new(HashMap::new()));
        let notifications: Notifications = Arc::new(NotificationSink::new());
        let (stdin, _stdin_rx) = mpsc::unbounded_channel();

        // When the server reports progress
        let progress = json!({
            "jsonrpc": "2.0",
            "method": "$/progress",
            "params": { "token": "rustAnalyzer/Roots Scanned", "value": { "kind": "begin" } },
        });
        dispatch(&progress, &pending, &diagnostics, &notifications, &stdin);

        // Then it is retained verbatim
        assert_eq!(notifications.drain(), vec![progress]);
    }

    /// Diagnostics are consumed into their own cache, so retaining them again would hand every
    /// drainer a stream of notifications it has no use for.
    #[test]
    fn does_not_retain_a_notification_it_consumes_itself() {
        // Given a client with nothing drained yet
        let pending = Pending::default();
        let diagnostics: DiagnosticsCache = Arc::new(Mutex::new(HashMap::new()));
        let notifications: Notifications = Arc::new(NotificationSink::new());
        let (stdin, _stdin_rx) = mpsc::unbounded_channel();

        // When diagnostics are published
        dispatch(
            &json!({
                "jsonrpc": "2.0",
                "method": "textDocument/publishDiagnostics",
                "params": { "uri": "file:///a.rs", "diagnostics": [] },
            }),
            &pending,
            &diagnostics,
            &notifications,
            &stdin,
        );

        // Then they land in the diagnostics cache and not in the backlog
        assert!(diagnostics.lock().unwrap().contains_key("file:///a.rs"));
        assert!(notifications.drain().is_empty());
    }

    /// rust-analyzer emits progress continuously, so a consumer that never drains must not be
    /// able to grow this without bound.
    #[test]
    fn drops_the_oldest_notification_once_the_backlog_is_full() {
        // Given a backlog filled to capacity
        let pending = Pending::default();
        let diagnostics: DiagnosticsCache = Arc::new(Mutex::new(HashMap::new()));
        let notifications: Notifications = Arc::new(NotificationSink::new());
        let (stdin, _stdin_rx) = mpsc::unbounded_channel();
        for n in 0..NOTIFICATION_BACKLOG {
            dispatch(
                &json!({ "jsonrpc": "2.0", "method": "$/progress", "params": { "n": n } }),
                &pending,
                &diagnostics,
                &notifications,
                &stdin,
            );
        }

        // When one more arrives
        dispatch(
            &json!({ "jsonrpc": "2.0", "method": "$/progress", "params": { "n": "last" } }),
            &pending,
            &diagnostics,
            &notifications,
            &stdin,
        );

        // Then the backlog is still capped, and it is the oldest that went
        let kept = notifications.drain();
        assert_eq!(kept.len(), NOTIFICATION_BACKLOG);
        assert_eq!(kept.first().unwrap().pointer("/params/n"), Some(&json!(1)));
        assert_eq!(
            kept.last().unwrap().pointer("/params/n"),
            Some(&json!("last"))
        );
    }

    #[test]
    fn acknowledges_register_capability_with_a_null_result() {
        // Given a server->client `client/registerCapability` request
        let id = json!(7);

        // When we build the reply
        let reply = server_request_reply("client/registerCapability", None, id);

        // Then it is a well-formed response with a null result
        assert_eq!(reply, json!({ "jsonrpc": "2.0", "id": 7, "result": null }));
    }

    /// A JSON-RPC error response carries no `result`. Reading `result` and defaulting to null
    /// turns every server error into a successful empty answer, which is how a
    /// `ContentModified` — the code rust-analyzer uses to mean "ask again" — was reaching
    /// callers as "the server had nothing to offer".
    #[test]
    fn hands_a_server_error_response_to_the_waiting_request() {
        // Given a request awaiting a response on id 4
        let pending = Pending::default();
        let diagnostics: DiagnosticsCache = Arc::new(Mutex::new(HashMap::new()));
        let notifications: Notifications = Arc::new(NotificationSink::new());
        let (stdin, _stdin_rx) = mpsc::unbounded_channel();
        let (tx, rx) = oneshot::channel();
        pending.lock().unwrap().waiting.insert(4, tx);

        // When the server answers it with a JSON-RPC error instead of a result
        dispatch(
            &json!({
                "jsonrpc": "2.0",
                "id": 4,
                "error": { "code": -32801, "message": "content modified" },
            }),
            &pending,
            &diagnostics,
            &notifications,
            &stdin,
        );

        // Then the waiting request is handed the error, not an empty success
        let delivered = rx.blocking_recv().expect("a response was delivered");
        let error = delivered.expect_err("a JSON-RPC error must not arrive as a result");
        assert_eq!(
            (error.code, error.message.as_str()),
            (-32801, "content modified")
        );
    }

    #[test]
    fn hands_a_successful_response_to_the_waiting_request() {
        // Given a request awaiting a response on id 5
        let pending = Pending::default();
        let diagnostics: DiagnosticsCache = Arc::new(Mutex::new(HashMap::new()));
        let notifications: Notifications = Arc::new(NotificationSink::new());
        let (stdin, _stdin_rx) = mpsc::unbounded_channel();
        let (tx, rx) = oneshot::channel();
        pending.lock().unwrap().waiting.insert(5, tx);

        // When the server answers with a result
        dispatch(
            &json!({ "jsonrpc": "2.0", "id": 5, "result": { "ok": true } }),
            &pending,
            &diagnostics,
            &notifications,
            &stdin,
        );

        // Then the result arrives unchanged
        let delivered = rx.blocking_recv().expect("a response was delivered");
        assert_eq!(
            delivered.expect("a successful result"),
            json!({ "ok": true })
        );
    }

    #[test]
    fn answers_workspace_configuration_with_one_null_per_requested_item() {
        // Given a `workspace/configuration` request for three items
        let params = json!({ "items": [{}, {}, {}] });

        // When we build the reply
        let reply = server_request_reply("workspace/configuration", Some(&params), json!(3));

        // Then the result is an array with one null per item
        assert_eq!(
            reply,
            json!({ "jsonrpc": "2.0", "id": 3, "result": [null, null, null] })
        );
    }

    /// The settings a launch answers `workspace/configuration` from in the tests below.
    fn a_servers_settings() -> Value {
        json!({ "fake": { "mode": "strict", "lint": { "level": 2 } } })
    }

    /// A `workspace/configuration` request's params asking for `sections`, one item each.
    fn a_configuration_request_for(sections: &[Option<&str>]) -> Value {
        let items: Vec<Value> = sections
            .iter()
            .map(|section| match section {
                Some(section) => json!({ "section": section }),
                None => json!({}),
            })
            .collect();
        json!({ "items": items })
    }

    #[test]
    fn answers_each_configuration_item_from_its_section_path() {
        // Given a request for a leaf and for a table of the settings
        let params = a_configuration_request_for(&[Some("fake.mode"), Some("fake.lint")]);

        // When it is answered from the settings
        let answer = configuration_answer(&a_servers_settings(), Some(&params));

        // Then each item gets the value at its dot-separated path
        assert_eq!(answer, json!(["strict", { "level": 2 }]));
    }

    #[test]
    fn answers_null_for_a_section_the_settings_lack() {
        // Given a request for a path the settings do not hold
        let params = a_configuration_request_for(&[Some("fake.missing"), Some("other")]);

        // When it is answered from the settings
        let answer = configuration_answer(&a_servers_settings(), Some(&params));

        // Then each absent path is null, one per item
        assert_eq!(answer, json!([null, null]));
    }

    #[test]
    fn answers_the_whole_settings_for_an_item_without_a_section() {
        // Given a request whose one item names no section
        let params = a_configuration_request_for(&[None]);

        // When it is answered from the settings
        let answer = configuration_answer(&a_servers_settings(), Some(&params));

        // Then the item gets the settings whole
        assert_eq!(answer, json!([a_servers_settings()]));
    }

    #[test]
    fn answers_one_null_per_item_when_the_launch_has_no_settings() {
        // Given a launch with no settings — Rust's — and a request for two items
        let params = a_configuration_request_for(&[Some("rust-analyzer"), None]);

        // When it is answered
        let answer = configuration_answer(&Value::Null, Some(&params));

        // Then every item is null, as before settings existed
        assert_eq!(answer, json!([null, null]));
    }
}
