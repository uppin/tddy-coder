# The stub diff's hunk placement differs from git's on repeated-line edits

Found by the differential fuzzer (scratch harness: build two repos with identical
content, run both diffs across formats, compare bytes) while implementing
#1323 (`git-stub-diff`).

At seed **1087** (case 87 of an `N=400` run; 86 cases clean before it) the unified
diff of a text file with many repeated lines (`}`, `    indented`, `line with spaces`)
places the `+` insertions differently from git: git slides the insertions to the
positions its indent heuristic prefers, the stub keeps them where the shortest edit
script put them. Both are valid diffs of the same content; the byte streams differ.
The exact texts are in the fuzzer scratch dir it prints (`/tmp/difffuzz-4-1087-*`);
re-running the harness at the same seed reproduces it.

Since then the fuzzer did not run to completion past that case in this changeset:
the remaining seeds up to 400 are unexplored, and later cases may show the same or
further placement-only divergences.

To close: make the stub's edit-script compaction match git's hunk-placement rules
for repeated lines (the slider/indent heuristics), or accept the placement as a
documented benign divergence with the fuzzer taught to normalize it. The stub stays:
this is correctness-neutral, since a patch either way applies to the same result —
`tddy-git-stub`'s conformance suite and every test this node unmarked passes today.
