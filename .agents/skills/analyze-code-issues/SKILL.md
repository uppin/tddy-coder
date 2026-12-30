---
name: analyze-code-issues
description: Run Rust CRAP analysis and duplicate-test detection before restructuring via tddy-tools analyze. Use when choosing refactor targets or when the user asks about high-risk untested Rust code.
---

# Analyze Code Issues (Rust)

Tool-backed targeting pass that feeds [`code-restructuring`](code-restructuring/SKILL.md). Complements `/analyze-clean-code` (LLM heuristic); does not replace it.

**v1 scope:** Rust only — complexity + CRAP, coverage capture, HTML report, duplicate-tests. No TypeScript, hot-files, large-files, or `issues` intersection CLI.

## When to use

- Before `code-restructuring` (mandatory prerequisite)
- When choosing which Rust modules to split first
- When the user asks about CRAP or duplicate test signatures

## Workflow

### 1. Identify the target

Rust crate path (directory with `Cargo.toml`). State scope in the output.

A crate with a `BUILD.bazel` in a Bazel workspace is captured through Bazel, any other through cargo
([which and why](../../../docs/ft/coder/rust-code-analysis.md#who-builds-the-tests)).

### 2. Establish a green baseline

```bash
./test -p <crate>                      # this repo: every crate is a Bazel crate
bazel test //packages/<crate>:all      # the same gate, spelled as Bazel targets
```

Do not analyze a red tree. Record pass/fail counts.

### 3. Collect coverage

From the repo root. cargo needs the nix dev shell (`llvm-cov` / `llvm-profdata` on PATH); Bazel needs only
`bazel` or `bazelisk` on PATH, or `TDDY_BAZEL` naming one:

```bash
tddy-tools analyze coverage --path packages/<crate> --coverage-dir coverage
```

Read the `note:` lines, which `analyze report` repeats: each names a test that this host did not run, ran
outside Bazel's sandbox, or saw fail. Coverage missing for that reason is not a finding about the code.

Produces:

```
coverage/
  rust-coverage-final.json
  per-test/<id>.meta.json
  per-test/<id>.rust.json
```

### 4. Generate CRAP report

```bash
tddy-tools analyze report --path packages/<crate> --coverage-dir coverage
```

Writes `coverage/report.html` and prints join rate on stderr. Missing artifacts exit non-zero.

### 5. Duplicate tests (optional)

```bash
tddy-tools analyze duplicate-tests --coverage-dir coverage
```

Writes `coverage/duplicate-tests/duplicate-tests.html` and `subset-tests.html`.

### 6. Verify by hand, then persist a record per finding

`coverage/` is **gitignored scratch**. A finding that stays there is gone by the next session, which
is why the CRAP scores this repo has produced before reached planning only when somebody
transcribed them into `docs/dev/todo/` by hand.

**Verify first.** Every analyzer has blind spots. Open the function, check the score is about what
you think it is about, and record what the tool got wrong. An unverified finding is a lead, not an
issue.

Then write one file per verified finding to **`packages/<pkg>/docs/code-issues/`**, following
[`deferred-work/references/code-issue-record.md`](../deferred-work/references/code-issue-record.md):

```
packages/tddy-session-lifecycle/docs/code-issues/crap-telegram-bot-callback-handler.md
```

**Reconcile, never duplicate.** One file per `(category, file, symbol)`. A re-run appends a
`Measurement history` row to the file that already names that symbol; it does not deposit a second
copy.

**A finding this run shows has gone is deleted** — but not by this skill. Closing a record is the
wrap's job (`/pr-wrap` step 7.5), because the deletion has to be tied to the change that caused it
and its final numbers recorded in that change's history entry. What this skill does on a re-run is
**re-measure**: append the row, and narrow a record whose finding has shrunk. If a record's finding
is gone with no change in flight to attribute it to, say so in the targeting note and let the
developer decide.

These records are what planning Step 2b reads, and they are the one thing this skill may write into
`packages/*/docs/` directly.

### 7. Produce a targeting note

Summarize for the developer:

- Top CRAP functions from `report.html` (complex **and** untested)
- Join rate from stderr. Closures with an expression body are never joined, so about 70% is normal; far less
  points to a path mismatch between complexity and coverage
- Duplicate signature groups (if run)
- The records written or reconciled, by path
- Whether any finding is already **claimed** by an open PR — if so it stays open, and say which PR
- **Hand off** — do not start restructuring in this skill

## CRAP formula

`CRAP = complexity² × (1 − coverage)³ + complexity`

Join key is `(file, declaration line)`, never function name.

## References

- [`deferred-work`](../deferred-work/SKILL.md) — the record this skill writes, and the policy around it
- [Rust code analysis](../../docs/ft/coder/rust-code-analysis.md)
- [`tddy-code-analysis` README](../../packages/tddy-code-analysis/README.md)
