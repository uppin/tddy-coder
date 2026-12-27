# 2026-09-09 — Coverage export hygiene: `normalize_export` and magic indices

**Category:** Future enhancement
**Source:** `/analyze-clean-code` on #462, carried through #466

In `packages/tddy-code-analysis/src/coverage/export.rs`:

- **`normalize_export` is about 100 lines at nesting depth 4.** It does two unrelated jobs inside three nested
  loops: decoding llvm-cov's positional region tuples and merging function records by max count. Extracting
  `parse_region(region_arr, filenames) -> Option<(String, RustRegion)>` and `record_function(entry, function,
  func_line)` leaves the outer loop at about 25 lines with nothing escaping; `by_file` stays local.
- **Magic indices into llvm-cov's region tuple**: `region_arr.len() < 8`, `[5]` for the file id, `[7]` for the
  kind, `[0..4]` for the span. Named constants, or a `RegionTuple` decode, name all seven at once. `"code"` and
  `"branch"` are restated as literals at the kind check while also being entries of `REGION_KINDS`, so the
  constant and the check can drift.
