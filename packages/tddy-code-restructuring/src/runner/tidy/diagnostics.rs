//! The compiler's json diagnostics, read as far as the gate and the tidy need them: cargo's
//! `--message-format json` lines, or rustc's own, as Bazel prints and files them.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

/// One `compiler-message`: where it points, what it says, and the edits it offers.
pub(in crate::runner) struct Diagnostic {
    pub code: Option<String>,
    pub level: String,
    pub message: String,
    /// The first primary span: `(file, line)`. `None` for a summary line such as "1 warning
    /// emitted".
    pub location: Option<(String, u64)>,
    /// The column of that span, counted from one; 0 with no location.
    pub column: u64,
    /// Every primary span — one per thing the message is about.
    pub primaries: Vec<Span>,
    /// The machine-applicable replacements its children suggest.
    pub fixes: Vec<Fix>,
    /// How many compilation units built the target this message came from: a library checked with
    /// `--all-targets` is built twice, once as itself and once with its tests, and each unit says
    /// every warning of the code they share. One when the message names no target.
    pub units: usize,
}

/// Bytes `start..end` of `file`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::runner) struct Span {
    pub file: String,
    pub start: usize,
    pub end: usize,
}

/// Replace `start..end` of `file` with `replacement`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::runner) struct Fix {
    pub file: String,
    pub start: usize,
    pub end: usize,
    pub replacement: String,
}

impl Fix {
    /// Whether the edit's range lies over `span` of the same file.
    pub fn covers(&self, span: &Span) -> bool {
        self.file == span.file && self.start <= span.start && span.end <= self.end
    }
}

/// Every diagnostic in a check's stdout. Lines that are not compiler messages — artifacts, the
/// build summary — are not diagnostics and are skipped.
pub(in crate::runner) fn parse(stdout: &str) -> Vec<Diagnostic> {
    let lines: Vec<Value> = stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .collect();
    let units = units_per_target(&lines);
    lines
        .iter()
        .filter(|line| line["reason"] == "compiler-message")
        .map(|line| {
            let root = line["target"]["src_path"].as_str().unwrap_or_default();
            diagnostic_of(&line["message"], units.get(root).copied().unwrap_or(1))
        })
        .collect()
}

/// Every diagnostic among `said`'s lines as rustc itself writes them (`--error-format json`): the
/// `.rustc-output` file of one compiled output, or a failed action's stderr as Bazel passes it on. Each
/// is from one of the `units` compilation units of its crate root. Lines that are not diagnostics, and
/// rustc's closing summaries, are skipped.
pub(in crate::runner) fn parse_rustc(said: &str, units: usize) -> Vec<Diagnostic> {
    said.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|message| message["$message_type"] == "diagnostic" && !is_a_summary(message))
        .map(|message| in_the_workspace(diagnostic_of(&message, units)))
        .collect()
}

/// Whether rustc is counting what it already said, not saying something.
fn is_a_summary(message: &Value) -> bool {
    let text = message["message"].as_str().unwrap_or_default();
    message["level"] == "failure-note"
        || (array_of(&message["spans"]).is_empty()
            && (text.starts_with("aborting due to")
                || text.ends_with("warning emitted")
                || text.ends_with("warnings emitted")))
}

/// `diagnostic` with its files named as the workspace names them. A crate that mixes generated sources with
/// its own is compiled from a copy under `bazel-out/<configuration>/bin/`.
fn in_the_workspace(mut diagnostic: Diagnostic) -> Diagnostic {
    let named = |file: &mut String| {
        if let Some((_, path)) = file
            .strip_prefix("bazel-out/")
            .and_then(|rest| rest.split_once("/bin/"))
        {
            *file = path.to_string();
        }
    };
    diagnostic
        .location
        .iter_mut()
        .for_each(|(file, _)| named(file));
    diagnostic
        .primaries
        .iter_mut()
        .for_each(|span| named(&mut span.file));
    diagnostic
        .fixes
        .iter_mut()
        .for_each(|fix| named(&mut fix.file));
    diagnostic
}

/// How many units finished per target source path: every unit ends with one `compiler-artifact`.
fn units_per_target(lines: &[Value]) -> BTreeMap<String, usize> {
    let mut units = BTreeMap::new();
    let artifacts = lines
        .iter()
        .filter(|line| line["reason"] == "compiler-artifact");
    for artifact in artifacts {
        let root = artifact["target"]["src_path"].as_str().unwrap_or_default();
        *units.entry(root.to_string()).or_default() += 1;
    }
    units
}

fn diagnostic_of(message: &Value, units: usize) -> Diagnostic {
    let spans = array_of(&message["spans"]);
    let primary: Vec<&Value> = spans
        .iter()
        .filter(|span| span["is_primary"] == true)
        .collect();
    Diagnostic {
        code: message["code"]["code"].as_str().map(str::to_string),
        level: text_of(&message["level"]),
        message: text_of(&message["message"]),
        location: primary.first().map(|span| location_of(span)),
        column: primary
            .first()
            .and_then(|span| span["column_start"].as_u64())
            .unwrap_or(0),
        primaries: primary.iter().map(|span| span_of(span)).collect(),
        fixes: array_of(&message["children"])
            .iter()
            .flat_map(|child| array_of(&child["spans"]))
            .filter_map(fix_of)
            .collect(),
        units,
    }
}

fn array_of(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

fn location_of(span: &Value) -> (String, u64) {
    (
        text_of(&span["file_name"]),
        span["line_start"].as_u64().unwrap_or(0),
    )
}

fn span_of(span: &Value) -> Span {
    Span {
        file: text_of(&span["file_name"]),
        start: span["byte_start"].as_u64().unwrap_or(0) as usize,
        end: span["byte_end"].as_u64().unwrap_or(0) as usize,
    }
}

/// The edit a span carries, when rustc is sure of it — `MachineApplicable` and nothing weaker.
fn fix_of(span: &Value) -> Option<Fix> {
    if span["suggestion_applicability"] != "MachineApplicable" {
        return None;
    }
    Some(Fix {
        file: text_of(&span["file_name"]),
        start: span["byte_start"].as_u64()? as usize,
        end: span["byte_end"].as_u64()? as usize,
        replacement: span["suggested_replacement"].as_str()?.to_string(),
    })
}

/// `file:line: error[code]: message` for each error among `diagnostics`, or `None` when none is one.
pub(in crate::runner) fn errors_of(diagnostics: &[Diagnostic]) -> Option<String> {
    let lines: Vec<String> = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == "error")
        .map(|diagnostic| {
            let (file, line) = diagnostic.location.clone().unwrap_or_default();
            format!(
                "{file}:{line}: error{}: {}",
                code_of(diagnostic),
                diagnostic.message
            )
        })
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// Each of `diagnostics` as rustc's `short` format writes it — `file:line:col: level[code]: message` —
/// once, however many units said it.
pub(in crate::runner) fn short_lines(diagnostics: &[Diagnostic]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    diagnostics
        .iter()
        .map(|diagnostic| {
            let place = diagnostic
                .location
                .as_ref()
                .map(|(file, line)| format!("{file}:{line}:{}: ", diagnostic.column))
                .unwrap_or_default();
            format!(
                "{place}{}{}: {}",
                diagnostic.level,
                code_of(diagnostic),
                diagnostic.message
            )
        })
        .filter(|line| seen.insert(line.clone()))
        .collect()
}

fn code_of(diagnostic: &Diagnostic) -> String {
    diagnostic
        .code
        .as_ref()
        .map(|code| format!("[{code}]"))
        .unwrap_or_default()
}
