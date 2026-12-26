//! Minimal unified diffs with git's hunk placement: common-prefix/suffix trimming, a
//! greedy Myers diff over hashed lines, change compaction, and hunk building with three
//! lines of context.
//!
//! Compaction slides maximal same-type runs (D-runs, I-runs) over matching equals lines:
//! an up pass, top to bottom, keeps a slide only when the unit reaches the change above
//! (a D-run leaving an I-run below it behind only merges into a run holding a D), then a
//! down pass, bottom to top, where a lone unit slides maximally and a bonded one (a change
//! directly above) only when it reaches the change below. Runs render dels-then-inss. The
//! rules were fitted against git's `-U0` placement on all 961 pairs over a two-line
//! alphabet up to length 4 (951 match; the 10 misses need a different Myers path), plus
//! targeted probes for slide direction, merge sides, and D/I asymmetries.

use std::collections::HashMap;

/// One line: its bytes without the terminator, and whether it had one. `"a"` and `"a\n"` are
/// different lines, as git treats them.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Line<'a> {
    pub bytes: &'a [u8],
    pub terminated: bool,
}

/// Split `data` into lines. An empty file has no lines; a trailing newline terminates the last.
pub fn split_lines(data: &[u8]) -> Vec<Line<'_>> {
    if data.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    for part in data.split_inclusive(|b| *b == b'\n') {
        match part.strip_suffix(b"\n") {
            Some(content) => lines.push(Line {
                bytes: content,
                terminated: true,
            }),
            None => lines.push(Line {
                bytes: part,
                terminated: false,
            }),
        }
    }
    lines
}

/// Whether git would call the pair binary: a NUL in the first 8000 bytes of either side.
pub fn is_binary(a: &[u8], b: &[u8]) -> bool {
    fn has_nul_early(data: &[u8]) -> bool {
        data.iter().take(8000).any(|b| *b == 0)
    }
    has_nul_early(a) || has_nul_early(b)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Edit {
    Eq,
    Del,
    Ins,
}

/// One hunk: the changed lines with up to three context lines around them. Starts are counts of
/// lines before the hunk (0-based); lengths are line counts.
pub struct Hunk {
    pub old_start: usize,
    pub old_len: usize,
    pub new_start: usize,
    pub new_len: usize,
    /// `(edit, old index, new index)` per rendered line.
    pub ops: Vec<(Edit, usize, usize)>,
}

const CONTEXT: usize = 3;

/// Diff `a` into `b`.
pub fn diff_lines<'a>(a: &[Line<'a>], b: &[Line<'a>]) -> Vec<Hunk> {
    build_hunks(&raw_script(a, b))
}

/// The full per-line script as `(edit, old index, new index)`, for three-way merges.
pub(crate) fn diff_script<'a>(a: &[Line<'a>], b: &[Line<'a>]) -> Vec<(Edit, usize, usize)> {
    let script = raw_script(a, b);
    let mut out = Vec::with_capacity(script.len());
    let (mut oa, mut na) = (0, 0);
    for edit in script {
        out.push((edit, oa, na));
        match edit {
            Edit::Eq => {
                oa += 1;
                na += 1;
            }
            Edit::Del => oa += 1,
            Edit::Ins => na += 1,
        }
    }
    out
}

/// The compacted Myers script over the whole file: Myers runs on the trimmed middles, then
/// the trimmed equals are padded back and compaction slides units over the full script, so
/// hunk building draws context from lines the trim removed.
fn raw_script<'a>(a: &[Line<'a>], b: &[Line<'a>]) -> Vec<Edit> {
    let (mut start, mut a_end, mut b_end) = (0, a.len(), b.len());
    while start < a_end && start < b_end && a[start] == b[start] {
        start += 1;
    }
    while a_end > start && b_end > start && a[a_end - 1] == b[b_end - 1] {
        a_end -= 1;
        b_end -= 1;
    }
    let middle = if start == a_end && start == b_end {
        Vec::new()
    } else if start == a_end {
        vec![Edit::Ins; b_end - start]
    } else if start == b_end {
        vec![Edit::Del; a_end - start]
    } else {
        myers(&a[start..a_end], &b[start..b_end])
    };
    let suffix = a.len() - a_end;
    debug_assert_eq!(suffix, b.len() - b_end);
    let mut ops: Vec<Op> = Vec::with_capacity(start + middle.len() + suffix);
    for i in 0..start {
        ops.push(Op {
            edit: Edit::Eq,
            oa: i,
            na: i,
        });
    }
    let (mut oa, mut na) = (start, start);
    for edit in middle {
        ops.push(Op { edit, oa, na });
        match edit {
            Edit::Eq => {
                oa += 1;
                na += 1;
            }
            Edit::Del => oa += 1,
            Edit::Ins => na += 1,
        }
    }
    for i in 0..suffix {
        ops.push(Op {
            edit: Edit::Eq,
            oa: oa + i,
            na: na + i,
        });
    }
    compact(&mut ops, a, b);
    // Runs render dels-then-inss; git never shows an insertion above a deletion.
    let mut out = Vec::with_capacity(ops.len());
    let mut i = 0;
    while i < ops.len() {
        if ops[i].edit == Edit::Eq {
            out.push(Edit::Eq);
            i += 1;
            continue;
        }
        let (mut del, mut ins) = (0, 0);
        while i < ops.len() && ops[i].edit != Edit::Eq {
            match ops[i].edit {
                Edit::Del => del += 1,
                Edit::Ins => ins += 1,
                Edit::Eq => unreachable!(),
            }
            i += 1;
        }
        out.extend(std::iter::repeat_n(Edit::Del, del));
        out.extend(std::iter::repeat_n(Edit::Ins, ins));
    }
    out
}

/// Number each distinct line; both sides share the numbering.
fn intern_lines<'a>(lines: &[Line<'a>], ids: &mut HashMap<Line<'a>, u32>) -> Vec<u32> {
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let next = ids.len() as u32;
        out.push(*ids.entry(*line).or_insert(next));
    }
    out
}

/// Greedy Myers diff of the trimmed middles; equal ends never reach here.
fn myers<'a>(a: &[Line<'a>], b: &[Line<'a>]) -> Vec<Edit> {
    let (n, m) = (a.len() as i32, b.len() as i32);
    let mut ids: HashMap<Line, u32> = HashMap::new();
    let a_ids = intern_lines(a, &mut ids);
    let b_ids = intern_lines(b, &mut ids);
    // V[k] = furthest x on diagonal k; diagonals run -d..=d, stored offset by max.
    let max = (n + m) as usize;
    let mut v = vec![0i32; 2 * max + 1];
    let mut trace: Vec<Vec<i32>> = Vec::new();
    let at = |v: &[i32], k: i32| v[(k + max as i32) as usize];
    let mut d_found = None;
    for d in 0..=(n + m) {
        for k in (-d..=d).step_by(2) {
            let x = if k == -d || (k != d && at(&v, k - 1) < at(&v, k + 1)) {
                at(&v, k + 1)
            } else {
                at(&v, k - 1) + 1
            };
            let mut x = x;
            let mut y = x - k;
            // `y` goes negative on far diagonals; only index the overlap.
            while x >= 0 && y >= 0 && x < n && y < m && a_ids[x as usize] == b_ids[y as usize] {
                x += 1;
                y += 1;
            }
            v[(k + max as i32) as usize] = x;
            if x >= n && y >= m {
                d_found = Some(d);
                break;
            }
        }
        trace.push(v.clone());
        if d_found.is_some() {
            break;
        }
    }
    let mut script = Vec::new();
    let (mut x, mut y) = (n, m);
    let mut d = d_found.unwrap_or(n + m);
    while d > 0 {
        let prev = &trace[(d - 1) as usize];
        let k = x - y;
        let down = k == -d || (k != d && at(prev, k - 1) < at(prev, k + 1));
        let (prev_k, prev_x) = if down {
            (k + 1, at(prev, k + 1))
        } else {
            (k - 1, at(prev, k - 1))
        };
        let prev_y = prev_x - prev_k;
        while x > prev_x && y > prev_y {
            script.push(Edit::Eq);
            x -= 1;
            y -= 1;
        }
        if down {
            script.push(Edit::Ins);
            y -= 1;
        } else {
            script.push(Edit::Del);
            x -= 1;
        }
        d -= 1;
    }
    while x > 0 && y > 0 {
        script.push(Edit::Eq);
        x -= 1;
        y -= 1;
    }
    script.reverse();
    script
}

/// One script op with the line numbers before it; slides keep these accurate.
#[derive(Clone, Copy)]
struct Op {
    edit: Edit,
    oa: usize,
    na: usize,
}

/// Slide compaction units (maximal D-runs and I-runs) over matching equals: an up pass
/// first, then a down pass. Each pass snapshots its units; a slide only permutes its own
/// span plus the equals it crosses, so snapshots stay valid.
fn compact<'a>(ops: &mut [Op], a: &[Line<'a>], b: &[Line<'a>]) {
    /// Maximal same-type change runs as `(del?, start, end)`.
    fn units(ops: &[Op]) -> Vec<(bool, usize, usize)> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < ops.len() {
            if ops[i].edit == Edit::Eq {
                i += 1;
                continue;
            }
            let del = ops[i].edit == Edit::Del;
            let mut j = i;
            while j < ops.len() && ops[j].edit != Edit::Eq && (ops[j].edit == Edit::Del) == del {
                j += 1;
            }
            out.push((del, i, j));
            i = j;
        }
        out
    }
    /// Recompute positions over a permuted span. The span's start position is
    /// unchanged by the permutation, but the op now sitting there carries a stale one,
    /// so callers save it before rotating and pass it in.
    fn rewalk(ops: &mut [Op], from: usize, to: usize, start: (usize, usize)) {
        let (mut oa, mut na) = start;
        for op in &mut ops[from..to] {
            op.oa = oa;
            op.na = na;
            match op.edit {
                Edit::Eq => {
                    oa += 1;
                    na += 1;
                }
                Edit::Del => oa += 1,
                Edit::Ins => na += 1,
            }
        }
    }
    // Up pass, top to bottom: a unit slides up over matching equals and stays only when
    // it reaches the change above. A D-run that started with an I-run directly below it
    // only merges into a run holding a D; anything else abutting suffices.
    for (del, mut s, e) in units(ops) {
        let (os, oe) = (s, e);
        let mut k = 0;
        while s - k > 0 && ops[s - k - 1].edit == Edit::Eq {
            let crossed = &ops[s - k - 1];
            let last = &ops[e - k - 1];
            let same = match del {
                true => a[last.oa] == a[crossed.oa],
                false => b[last.na] == b[crossed.na],
            };
            if !same {
                break;
            }
            k += 1;
        }
        s -= k;
        let start = (ops[s].oa, ops[s].na);
        ops[s..oe].rotate_left(k);
        rewalk(ops, s, oe, start);
        let mut keep = s > 0 && ops[s - 1].edit != Edit::Eq;
        if keep && del && oe < ops.len() && ops[oe].edit == Edit::Ins {
            let mut j = s - 1;
            let mut has_del = false;
            while ops[j].edit != Edit::Eq {
                has_del = has_del || ops[j].edit == Edit::Del;
                if j == 0 {
                    break;
                }
                j -= 1;
            }
            keep = has_del;
        }
        if !keep {
            let start = (ops[s].oa, ops[s].na);
            ops[s..oe].rotate_right(os - s);
            rewalk(ops, s, oe, start);
        }
    }
    // Down pass, bottom to top: a lone unit slides maximally over matching equals; a
    // bonded one (a change directly above) only when it reaches the change below.
    for (del, mut s, mut e) in units(ops).into_iter().rev() {
        let os = s;
        let bonded = s > 0 && ops[s - 1].edit != Edit::Eq;
        let mut k = 0;
        while e + k < ops.len() && ops[e + k].edit == Edit::Eq {
            let crossed = &ops[e + k];
            let first = &ops[s + k];
            let same = match del {
                true => a[first.oa] == a[crossed.oa],
                false => b[first.na] == b[crossed.na],
            };
            if !same {
                break;
            }
            k += 1;
        }
        s += k;
        e += k;
        // The unit moved down k: [U E..] becomes [E.. U] within [os, e).
        let start = (ops[os].oa, ops[os].na);
        ops[os..e].rotate_left(e - k - os);
        rewalk(ops, os, e, start);
        let reached = e < ops.len() && ops[e].edit != Edit::Eq;
        if bonded && !reached {
            let start = (ops[os].oa, ops[os].na);
            ops[os..e].rotate_right(e - s);
            rewalk(ops, os, e, start);
        }
    }
    debug_assert!(check_ops(ops, a, b));
}

/// Every op consumes in-bounds lines, equals pair identical lines, and consumption is
/// consecutive from (0, 0). Debug-only: slides permute annotations, and drift here would
/// silently misplace hunks or panic on indexing. Compiled in every profile: `debug_assert!`
/// type-checks its argument even where debug assertions are off, and only skips the call.
fn check_ops(ops: &[Op], a: &[Line], b: &[Line]) -> bool {
    let (mut oa, mut na) = (0, 0);
    for op in ops {
        if op.oa != oa || op.na != na {
            return false;
        }
        match op.edit {
            Edit::Eq => {
                if oa >= a.len() || na >= b.len() || a[oa] != b[na] {
                    return false;
                }
                oa += 1;
                na += 1;
            }
            Edit::Del => {
                if oa >= a.len() {
                    return false;
                }
                oa += 1;
            }
            Edit::Ins => {
                if na >= b.len() {
                    return false;
                }
                na += 1;
            }
        }
    }
    oa == a.len() && na == b.len()
}

fn build_hunks(script: &[Edit]) -> Vec<Hunk> {
    // Change runs with their surroundings.
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < script.len() {
        if script[i] == Edit::Eq {
            i += 1;
            continue;
        }
        let start = i;
        while i < script.len() && script[i] != Edit::Eq {
            i += 1;
        }
        runs.push((start, i));
    }
    if runs.is_empty() {
        return Vec::new();
    }
    // Merge runs joined by at most twice the context.
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (start, end) in runs {
        if let Some(last) = merged.last_mut() {
            if start - last.1 <= 2 * CONTEXT {
                last.1 = end;
                continue;
            }
        }
        merged.push((start, end));
    }
    // Render each merged run with its context.
    let mut hunks = Vec::new();
    // Line numbers at each script position.
    let mut old_at = vec![0usize; script.len() + 1];
    let mut new_at = vec![0usize; script.len() + 1];
    for (i, edit) in script.iter().enumerate() {
        old_at[i + 1] = old_at[i] + usize::from(*edit != Edit::Ins);
        new_at[i + 1] = new_at[i] + usize::from(*edit != Edit::Del);
    }
    for (start, end) in merged {
        let from = start.saturating_sub(CONTEXT);
        let to = (end + CONTEXT).min(script.len());
        let mut ops = Vec::new();
        for (k, edit) in script[from..to].iter().enumerate() {
            let (oa, na) = (old_at[from + k], new_at[from + k]);
            ops.push((*edit, oa, na));
        }
        hunks.push(Hunk {
            old_start: old_at[from],
            old_len: old_at[to] - old_at[from],
            new_start: new_at[from],
            new_len: new_at[to] - new_at[from],
            ops,
        });
    }
    hunks
}

/// The `@@` trailer: the nearest line above the hunk whose first byte is ASCII
/// alphanumeric, `_` or `$`, cut to 80 bytes, then stripped of trailing spaces, tabs and
/// carriage returns. Nothing matches (digits, punctuation, blank, high bytes) and the scan
/// keeps going to the top of the file; form feeds and vertical tabs are kept. Probed
/// against git 2.39 (first byte, nearest-wins, distance, 80-byte cap, tab counting as one
/// byte, truncate-before-strip order, strip set).
pub fn funcname<'a>(old: &[Line<'a>], old_start: usize) -> Option<&'a [u8]> {
    for line in old[..old_start.min(old.len())].iter().rev() {
        if !matches!(
            line.bytes.first(),
            Some(b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$')
        ) {
            continue;
        }
        let mut name = &line.bytes[..line.bytes.len().min(80)];
        while matches!(name.last(), Some(b' ' | b'\t' | b'\r')) {
            name = &name[..name.len() - 1];
        }
        return Some(name);
    }
    None
}

/// `@@ -a[,b] +c[,d] @@`, with git's elisions (a count of 1 is bare).
pub fn hunk_header(hunk: &Hunk) -> String {
    fn range(start: usize, len: usize) -> String {
        if len == 1 {
            format!("{}", start + 1)
        } else if len == 0 {
            format!("{start},0")
        } else {
            format!("{},{}", start + 1, len)
        }
    }
    format!(
        "@@ -{} +{} @@",
        range(hunk.old_start, hunk.old_len),
        range(hunk.new_start, hunk.new_len)
    )
}
