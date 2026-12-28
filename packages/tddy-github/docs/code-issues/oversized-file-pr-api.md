# oversized-file: pr_api.rs

**Location:** `packages/tddy-github/src/pr_api.rs`
**Category:** oversized-file
**Detected:** 2026-09-22 by `/pr-wrap` step 3.5 on #492, measured by hand
**Metrics:** **≈ 915 production lines** of 1,292 total · the budget gate reports **315** · 2 test modules, 379 lines
**Restructure:** required — split by trait, `/code-restructuring` territory
**Status:** Open — partially reduced 2026-12-28 (the values, traits and pure parsers moved to the crate's `api`; ≈ 651 production lines remain); still over budget
**Moved:** was `packages/tddy-workflow-recipes/src/orchestrate_pr_stack/github.rs` — relocated byte-identical by #492 (`#carve` 6/11)

## Measurement history

| Run | Production lines | Gate count | Note |
|---|---|---|---|
| 2026-09-22 | ≈ 915 | 315 | first detection, at the file's new home; unchanged by the move |
| 2026-10-08 | 1,018 | 393 | 922 on `origin/master` → 1,018 production lines by the inline-test-block rule (the gate's naive count 315 → 393) after `#keyring` 9/9 (#516): +96, `RealGithubPrApi::asking`, `asking_the_session_host`, `with_api_base`, the per-call token resolution and the `TokenSource` enum. Deferred: the file is already the subject of this record |
| 2026-11-22 | 954 | 416 | 1,017 → 954 production lines (inline-test-block rule; total 1,428 → 1,365) after `#workqueue` 2/14 (#1003): the `GithubPrInsightApi` reads now delegate their JSON parsing to `pr_json.rs` / `check_runs.rs` (−63); the gate's naive count rose 393 → 416 from the richer `CheckRun` / `CheckStatus` and the review/comment `id` fields in the DTO block. Better, not clean |
| 2026-12-03 | 954 | 416 | #1107 (`#pr-groups` 1/5), unchanged by line: two visibility widenings (`api_base`, `require_token` → `pub(crate)`) so the new `stacks.rs` `GithubStackApi` impl can reach them — the stack read lives in its own module |
| 2026-12-26 | 1,369 total | 420 | **worse** by 2 (1,367 → 1,369 total; 418 → 420 to the first `#[cfg(test)]`): `#flat-deps` 9/15 (#1379), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-28 | 1,059 total | 155 | #1462 (`#flat-api` 7/9): the DTOs, both traits and the pure parsers moved to the crate's `api` (`tddy-github/api/pr_api.rs`, 313 lines); this file keeps `RealGithubPrApi`, its JSON helpers and the search-qualifier builder — **better, not clean**: 1,369 → 1,059 total, and the layout trap stands (production code resumes after the test modules at line 564: ~651 real production lines to the gate's 155) |

## What the tool found

The file-length gate counts production lines **to the first `#[cfg(test)]`**, and here that line is
316. But production code resumes after it:

| Lines | What |
|---|---|
| 1–315 | DTOs (`PrRef`, `PrState`, `PrView`, `PrDetail`, `PrFile`, `CheckRun`, `PrReview`, …), the `GithubPrApi` and `GithubPrInsightApi` traits, `RealGithubPrApi` and its constructor |
| 316–630 | `#[cfg(test)] mod tests` |
| 631–654 | `owner_repo_from_remote_url` — production |
| 655–718 | `#[cfg(test)] mod real_impl_tests` |
| 719–910 | `impl GithubPrApi for RealGithubPrApi` — production |
| 911–948 | JSON helpers — production |
| 949–1292 | `impl GithubPrInsightApi for RealGithubPrApi`, `scoped_value`, `search_qualifiers` — production |

So the gate reads 315 and the file really carries about 915. **This is not a defect in the gate** —
it measures the repo's convention — but it means a file laid out like this one is invisible to it,
and "under budget" here would be false.

## Why it matters here

`pr_api` is the PR-stack's whole view of GitHub: every repoint, merge, adoption and insight call goes
through these two traits. It is the file `#carve` 10/11 (`pr-stack-crate`) consumes, and it grows
every time the PR-stack surface asks GitHub something new.

## What would close it

Two cuts, both along seams the file already has:

1. **Layout first, which is free:** move both `impl` blocks and the JSON/qualifier helpers above
   the test modules, so the gate measures what is really there. Pure reorder.
   `owner_repo_from_remote_url` is gone from this file — #1462 moved it to the `api`.
2. **Then split by trait:** `impl GithubPrApi` (`lifecycle.rs` — open, merge, repoint, create,
   close), `impl GithubPrInsightApi` (`insight.rs` — files, checks, reviews, comments, search; the
   DTO, trait and parser half already lives in the crate's `api` since #1462, and its check-run and
   review parsing in the api's `pr_json.rs` / `check_runs.rs`). Each lands well under 500.
   `pub use` at `pr_api`'s root keeps every path.

## Verified by hand

2026-09-22: outlined top-level items and `#[cfg(test)]` gates with `awk`; confirmed both
`impl … for RealGithubPrApi` blocks are outside any test module; subtracted the two test modules'
line spans from the total. The byte-identity of the move was checked with
`git show HEAD:<old path> | diff - <new path>` (empty), so the size is inherited, not grown.
