//! `report` subcommand: a session reports its progress to **its own** work item
//! (`#queue-truth` 11/12).
//!
//! ```text
//! tddy-tools report --queue <owner-session-id> --item n11 --status "red phase done: 6 failing tests"
//! tddy-tools report --queue <owner-session-id> --item n11 --note "contract pushed" --badge phase=red:warning
//! tddy-tools report --queue <owner-session-id> --item n11 --host <daemon-instance-id> --status "green"
//! ```
//!
//! It calls `work_item_report` through the session and transport every session tool call uses
//! ([`crate::session_ports::session_tool_client`]) and prints the daemon's answer as one JSON
//! line. The daemon answers once the queue's host has the report, so a success means the item shows
//! it. `tddy-tools send` stays for conversation.
//!
//! Not fail-quiet: a refusal (the daemon names why — another session's item, a queue's host that
//! did not answer), an unreachable daemon or a report with nothing in it exits non-zero with the
//! reason on stderr.

use clap::Args;
use serde_json::{json, Value};

/// How long `work_item_report` may take — it may be forwarded to the queue's host — before
/// `report` gives up on it.
const REPORT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

/// What `tddy-tools report` reports.
#[derive(Debug, Args)]
pub struct ReportArgs {
    /// The work queue — the id of the session that owns it.
    #[arg(long = "queue", value_name = "SESSION_ID")]
    pub queue_id: String,

    /// Your work item, as the queue lists it.
    #[arg(long = "item", value_name = "ITEM_ID")]
    pub item_id: String,

    /// The host that holds the queue; omit it for this host.
    #[arg(long = "host", value_name = "DAEMON_INSTANCE_ID")]
    pub daemon_instance_id: Option<String>,

    /// One line: where the work is.
    #[arg(long)]
    pub status: Option<String>,

    /// A note kept in the item's change log.
    #[arg(long)]
    pub note: Option<String>,

    /// A badge, `key=text` or `key=text:tone` (tone: info, success, warning, danger); `key=` clears
    /// it. Repeatable.
    #[arg(long = "badge", value_name = "KEY=TEXT[:TONE]")]
    pub badges: Vec<String>,
}

/// Report what `args` describe, from the session the environment names; the process exit code.
pub async fn run_report(args: ReportArgs) -> i32 {
    match report(args).await {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("tddy-tools report: {message}");
            1
        }
    }
}

/// Send the report, printing the daemon's answer as one JSON line on stdout.
async fn report(args: ReportArgs) -> Result<(), String> {
    let call = the_call_of(&args)?;
    let client = crate::session_ports::session_tool_client();
    let dispatched = client.dispatch_session_tool("work_item_report", call);
    let answer = tokio::time::timeout(REPORT_TIMEOUT, dispatched)
        .await
        .map_err(|_| {
            "work_item_report did not answer in 60 s: the report may not be delivered".to_string()
        })?;
    let value: Value = serde_json::from_str(&answer)
        .map_err(|e| format!("work_item_report answered unreadable JSON ({e}): {answer}"))?;
    if value["is_error"].as_bool() == Some(true) {
        return Err(value["error"]
            .as_str()
            .unwrap_or("the report was not delivered: the tool call was refused")
            .to_string());
    }
    println!("{}", serde_json::to_string(&value).unwrap_or_default());
    Ok(())
}

/// The `work_item_report` arguments `args` describe; a report with nothing in it is refused here.
fn the_call_of(args: &ReportArgs) -> Result<Value, String> {
    if args.status.is_none() && args.note.is_none() && args.badges.is_empty() {
        return Err("nothing to report: give --status, --note or --badge".to_string());
    }
    let mut call = json!({ "queue_id": args.queue_id, "item_id": args.item_id });
    if let Some(host) = &args.daemon_instance_id {
        call["daemon_instance_id"] = json!(host);
    }
    if let Some(status) = &args.status {
        call["status"] = json!(status);
    }
    if let Some(note) = &args.note {
        call["note"] = json!(note);
    }
    if !args.badges.is_empty() {
        call["badges"] = json!(args
            .badges
            .iter()
            .map(|badge| parse_badge(badge))
            .collect::<Result<Vec<_>, _>>()?);
    }
    Ok(call)
}

const TONES: [&str; 4] = ["info", "success", "warning", "danger"];

/// `key=text`, `key=text:tone` or `key=` as a badge of the tool's arguments.
fn parse_badge(badge: &str) -> Result<Value, String> {
    let (key, rest) = badge
        .split_once('=')
        .ok_or_else(|| format!("badge {badge:?}: write it as key=text or key=text:tone"))?;
    let (text, tone) = match rest.rsplit_once(':') {
        Some((text, tone)) if TONES.contains(&tone) => (text, Some(tone)),
        _ => (rest, None),
    };
    let mut parsed = json!({ "key": key, "text": text });
    if let Some(tone) = tone {
        parsed["tone"] = json!(tone);
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(badges: &[&str]) -> ReportArgs {
        ReportArgs {
            queue_id: "owner".to_string(),
            item_id: "n11".to_string(),
            daemon_instance_id: None,
            status: None,
            note: None,
            badges: badges.iter().map(|b| b.to_string()).collect(),
        }
    }

    #[test]
    fn a_badge_is_key_text_and_an_optional_tone() {
        assert_eq!(
            (
                parse_badge("phase=red:warning").unwrap(),
                parse_badge("phase=red").unwrap(),
                parse_badge("note=see: the log").unwrap(),
                parse_badge("phase=").unwrap(),
                parse_badge("phase").is_err(),
            ),
            (
                json!({ "key": "phase", "text": "red", "tone": "warning" }),
                json!({ "key": "phase", "text": "red" }),
                json!({ "key": "note", "text": "see: the log" }),
                json!({ "key": "phase", "text": "" }),
                true,
            )
        );
    }

    #[test]
    fn a_report_with_nothing_in_it_is_refused_before_a_call_is_made() {
        assert!(the_call_of(&args(&[])).is_err());
    }

    #[test]
    fn the_call_names_the_queue_item_and_what_is_reported() {
        let mut report = args(&["phase=red:warning"]);
        report.status = Some("red".to_string());
        report.daemon_instance_id = Some("host-a".to_string());

        assert_eq!(
            the_call_of(&report).unwrap(),
            json!({
                "queue_id": "owner",
                "item_id": "n11",
                "daemon_instance_id": "host-a",
                "status": "red",
                "badges": [{ "key": "phase", "text": "red", "tone": "warning" }],
            })
        );
    }
}
