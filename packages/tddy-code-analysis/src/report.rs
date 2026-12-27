//! HTML coverage and duplicate-test reports.

use std::collections::BTreeMap;
use std::path::Path;

use crate::capture_notes::load_capture_notes_on;
use crate::complexity_cache::{cached_file_complexity, ComplexityCache};
use crate::coverage::TestMeta;
use crate::crap::{join_rust_function_metrics, FunctionMetric, JoinResult};
use crate::duplicate_tests::DuplicateAnalysis;
use crate::error::Result;

/// `coverage/report.html` with a Highest CRAP leaderboard, and the join it was built from.
///
/// `cache` holds the complexity scores. A one-shot caller passes
/// [`crate::complexity_cache::PassThroughComplexityCache`] and scores the tree once, as this
/// function always did; a process that reports on the same tree more than once passes
/// [`crate::complexity_cache::InMemoryComplexityCache`] and rescores only the files that changed.
///
/// `fs` is the filesystem port it goes through.
pub fn generate_report_on(
    fs: &dyn tddy_fs_contract::Fs,
    coverage_dir: &Path,
    crate_root: &Path,
    cache: &dyn ComplexityCache,
) -> Result<JoinResult> {
    let rust_final = crate::coverage::load_rust_final_on(fs, coverage_dir)?;
    let _metas = crate::coverage::load_per_test_meta_on(fs, coverage_dir)?;

    let mut complexity_by_file = BTreeMap::new();
    let mut pending = vec![crate_root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for path in fs.read_dir(&dir)? {
            match fs.metadata(&path)?.kind {
                tddy_fs_contract::FsKind::Dir => pending.push(path),
                tddy_fs_contract::FsKind::File => {
                    if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                        continue;
                    }
                    if path.to_string_lossy().contains("/target/") {
                        continue;
                    }
                    let text = fs.read_to_string(&path)?;
                    let abs = fs
                        .canonicalize(&path)
                        .unwrap_or_else(|_| path.to_path_buf());
                    let measured = cached_file_complexity(cache, &text)?;
                    complexity_by_file.insert(abs.display().to_string(), measured);
                }
                _ => continue,
            }
        }
    }

    let joined = join_rust_function_metrics(&rust_final, &complexity_by_file);
    let html = render_coverage_html(&joined, &load_capture_notes_on(fs, coverage_dir)?);
    fs.write(&report_path(coverage_dir), html.as_bytes())?;

    // What the join amounted to is returned rather than printed: a front end renders it (the
    // command line to stderr, the daemon into its response), and a library that printed it would
    // corrupt the framing of any caller that speaks a protocol on its own stdout.
    Ok(joined)
}

/// Where [`generate_report_on`] writes its leaderboard, so a caller can say where to look for it
/// without re-deriving the name.
#[must_use]
pub fn report_path(coverage_dir: &Path) -> std::path::PathBuf {
    coverage_dir.join("report.html")
}

/// What the capture noted, above the leaderboard it qualifies.
fn render_capture_notes(notes: &[String]) -> String {
    if notes.is_empty() {
        return String::new();
    }
    let items: String = notes
        .iter()
        .map(|note| format!("<li>{}</li>\n", html_escape(note)))
        .collect();
    format!("<h1>Notes of the capture</h1>\n<ul>\n{items}</ul>\n")
}

fn render_coverage_html(joined: &JoinResult, notes: &[String]) -> String {
    let notes = render_capture_notes(notes);
    let mut rows = String::new();
    for metric in joined.functions.iter().take(50) {
        rows.push_str(&format!(
            "<tr><td>{:.1}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            metric.crap,
            html_escape(&metric.file),
            metric.line,
            html_escape(&metric.name),
            metric.complexity,
        ));
    }
    format!(
        r#"<!DOCTYPE html>
<html><head><meta charset="utf-8"><title>Rust Coverage Report</title>
<style>body{{font-family:system-ui;margin:2rem}}table{{border-collapse:collapse}}td,th{{border:1px solid #ccc;padding:.4rem .6rem}}</style>
</head><body>
{notes}<h1>Highest CRAP</h1>
<table><thead><tr><th>CRAP</th><th>File</th><th>Line</th><th>Function</th><th>Complexity</th></tr></thead>
<tbody>{rows}</tbody></table>
</body></html>"#
    )
}

/// Write duplicate-tests HTML pages under `out_dir`.
///
/// `cancelled` is the detection's, passed straight through: the pages are written from its result,
/// so a detection that stopped writes none of them. Pass `&crate::never_cancelled` when nobody can
/// hang up.
///
/// `fs` is the filesystem port it goes through.
pub fn generate_duplicate_tests_report_on(
    fs: &dyn tddy_fs_contract::Fs,
    coverage_dir: &Path,
    out_dir: &Path,
    min_signature: usize,
    subset_ratio: f64,
    include_test_sources: bool,
    cancelled: &dyn Fn() -> bool,
) -> Result<DuplicateAnalysis> {
    fs.create_dir_all(out_dir)?;
    let analysis = crate::duplicate_tests::analyze_coverage_dir_on(
        fs,
        coverage_dir,
        min_signature,
        subset_ratio,
        include_test_sources,
        cancelled,
    )?;

    let identical_html = render_duplicate_html("Identical test signatures", &analysis.identical);
    fs.write(
        &out_dir.join("duplicate-tests.html"),
        identical_html.as_bytes(),
    )?;

    let subset_html = render_subset_html(&analysis.subsets);
    fs.write(&out_dir.join("subset-tests.html"), subset_html.as_bytes())?;

    Ok(analysis)
}

fn render_duplicate_html(title: &str, groups: &[crate::duplicate_tests::DuplicateGroup]) -> String {
    let mut body = String::new();
    for group in groups {
        body.push_str(&format!(
            "<h2>{} keys — {} tests</h2><ul>",
            group.signature_size,
            group.tests.len()
        ));
        for test in &group.tests {
            body.push_str(&format!("<li>{}</li>", html_escape(test)));
        }
        body.push_str("</ul>");
    }
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title}</title></head><body><h1>{title}</h1>{body}</body></html>"
    )
}

fn render_subset_html(relations: &[crate::duplicate_tests::SubsetRelation]) -> String {
    let mut rows = String::new();
    for rel in relations {
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{:.0}%</td></tr>",
            html_escape(&rel.subset),
            html_escape(&rel.superset),
            rel.subset_size,
            rel.superset_size,
            rel.ratio * 100.0,
        ));
    }
    format!(
        r#"<!DOCTYPE html><html><head><meta charset="utf-8"><title>Subset tests</title>
<style>table{{border-collapse:collapse}}td,th{{border:1px solid #ccc;padding:.4rem}}</style>
</head><body><h1>Subset relations</h1>
<table><thead><tr><th>Subset</th><th>Superset</th><th>Subset size</th><th>Superset size</th><th>Ratio</th></tr></thead>
<tbody>{rows}</tbody></table></body></html>"#
    )
}

fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[allow(dead_code)]
fn _test_meta_line(_meta: &TestMeta) -> Option<u32> {
    _meta.line
}

#[allow(dead_code)]
fn _function_metric_crap(m: &FunctionMetric) -> f64 {
    m.crap
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::complexity_cache::PassThroughComplexityCache;
    use tddy_fs_contract::Fs;

    /// A capture of nothing, with the notes `notes` holds.
    fn a_capture_noting(notes: &str) -> std::sync::Arc<dyn Fs> {
        let fs = tddy_fs_testing::mem_fs();
        fs.create_dir_all(Path::new("/coverage/per-test"))
            .expect("the artifacts' directory");
        fs.create_dir_all(Path::new("/crate")).expect("the crate");
        for (file, contents) in [
            ("/coverage/rust-coverage-final.json", "{}"),
            (
                "/coverage/per-test/1.meta.json",
                r#"{"id":"1","name":"t","full_name":"t","spec":"s","line":null,"status":"passed","durationMs":0,"lang":"rust"}"#,
            ),
            ("/coverage/capture-notes.json", notes),
        ] {
            fs.write(Path::new(file), contents.as_bytes())
                .expect("an artifact");
        }
        fs
    }

    fn html_reported_on(fs: &dyn Fs) -> String {
        generate_report_on(
            fs,
            Path::new("/coverage"),
            Path::new("/crate"),
            &PassThroughComplexityCache,
        )
        .expect("a report");
        fs.read_to_string(Path::new("/coverage/report.html"))
            .expect("the page")
    }

    #[test]
    fn the_report_says_what_its_capture_did_not_run() {
        // Given
        let capture = a_capture_noting(r#"["not run: <tests/slow.rs>"]"#);

        // When
        let html = html_reported_on(capture.as_ref());

        // Then
        assert!(
            html.contains("<li>not run: &lt;tests/slow.rs&gt;</li>"),
            "{html}"
        );
    }

    #[test]
    fn the_report_of_a_capture_with_nothing_to_note_has_no_notes() {
        // Given
        let capture = a_capture_noting("[]");

        // When
        let html = html_reported_on(capture.as_ref());

        // Then
        assert!(!html.contains("Notes of the capture"), "{html}");
    }
}
