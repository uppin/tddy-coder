---
description: Produce a ready-for-review PR - open it ready, or turn the branch's draft ready - with the docs wrapped first; never leaves a draft and never readies an unwrapped changeset. Stack-aware base detection.
---

User wants this branch's PR **ready for review** on GitHub.

# Create Pull Request — ready for review

## What `/pr` produces

A PR that GitHub shows as **Ready for review**, by one of two endings:

- **No PR for the branch yet** → it opens one, ready (never `--draft`).
- **A draft PR exists for the branch** → it turns that draft ready (`gh pr ready`); it never opens a
  second PR.

Leaving draft requires the wrap, with no exception. `/pr` does not wrap by a procedure of its own:
when the branch carries its own `1-WIP/` documents it runs `/pr-wrap`, then readies the PR; on an
ad-hoc branch there is nothing to wrap. Either way the readiness gate in step 6 runs immediately
before the PR goes ready, so no path readies a PR whose own `1-WIP/` documents are unwrapped. A
halted `/pr` leaves the PR exactly as it found it — a draft stays a draft.

| Command | Leaves the PR | Wraps the docs |
|---|---|---|
| `/pr` | ready — opened ready, or draft → ready | yes, through `/pr-wrap` — before the PR goes ready |
| `/draft-pr` | draft | no — the changeset stays in `1-WIP/` |
| `/update-pr` | as it was — pushes commits, never changes draft or ready | no |

Wanting a draft is `/draft-pr`'s job, never this command's.

> **If this branch is part of a PR stack**, load the `pr-stack` skill
> (`.agents/skills/pr-stack/SKILL.md`) first — it owns the base-resolution rules, the title
> convention and the landing order that the steps below only summarise. Related commands:
> `/add-to-pr-stack`, `/pr-stack-rebase`, `/repoint`, `/merge-pr-stack`.

## Process

### 1. Branch Check

- **If on `main` or `master`**: choose a branch name that describes the change (the user's, when they gave one) and create it from `master` before proceeding — `git checkout -b <feature-branch-name>` — then commit there and push with tracking (`git push -u origin <feature-branch-name>`).
  - **Why**: never push `master` to a differently-named remote branch; it is error-prone and confusing.
- **If on a different branch that is unrelated to the current change**: create a new branch for this change from `master`, and say so in the report.
- **If the user has already created the relevant branch**: use it as-is.

### 2. Determine the PR base (stack-aware)

Do NOT assume the base is `origin/master`. Detect it:

1. **Default branch**: `git symbolic-ref --short refs/remotes/origin/HEAD` (fallback: `master`, then `main`). This is the base when the branch is standalone.
2. **Already has an open PR?** `gh pr list --state open --head <current-branch> --json number,baseRefName`. If a PR exists for the current branch, you are **updating** it — keep its existing `baseRefName` and skip to step 3 (do not re-detect).
3. **In a stack** — this branch is based on another open PR's branch. Two signals, either is enough:
   - per-PR documents are attached to this session: a `changeset.md` carrying `## Responsibility` / `## Boundaries` / `## Dependencies` / `## Draft PR contract`;
   - the branch is named `feature/<stack-slug>/<node>` and another branch under the same `feature/<stack-slug>/` namespace has an open PR.

   The base is then **the parent node's branch**, which the attached `changeset.md` names under `## Dependencies`. Do not guess it from ancestry — the stack is a DAG and a node may have several parents. See the `pr-stack` skill.
4. **Detecting it from the open PRs:**
   - `gh pr list --state open --json number,headRefName,baseRefName`
   - For each open PR's `headRefName` (excluding the current branch), test ancestry: `git merge-base --is-ancestor origin/<headRefName> HEAD`. Fetch first if the ref is stale (`git fetch origin <headRefName>`).
   - Branches that pass are **stack ancestors**. The **stack parent** is the closest one — the ancestor whose tip is itself an ancestor of HEAD with no other open-PR branch in between (smallest `git rev-list --count origin/<headRefName>..HEAD`).
5. **Choose the base**:
   - In a stack → base = the predecessor's branch (note its PR number — this PR stacks on it).
   - Ad-hoc stack parent found → base = the stack parent's `headRefName` (note its PR number).
   - Else → base = the default branch from step 1.
6. If multiple candidate stack parents, or the detected base is not `master`/`main`, **decide from the evidence** (the branch's merge-base, the parent PR's changeset, the registered `gh stack`) and record the chosen base and why in the PR's `## Decisions` — basing a PR on the wrong branch misroutes the stack.

### 3. Analyze Changes

- Run `git status` and `git diff` to understand what has changed.
- Run `git log <base>..HEAD` to see all commits on this branch (use the detected base, not `master`).
- Identify which files are relevant to the feature and which are unrelated.

### 4. Compose Commit (if needed)

- If there are uncommitted changes, stage only the files relevant to the feature. Add relevant files that are not yet tracked by git.
- **CRITICAL**: only include files that are relevant to the PR. Do NOT include unrelated files, generated artifacts, or temporary files.
- If there are unrelated functional changes, leave them out of this PR (uncommitted) and name them in the report.
- Write a clear commit message summarizing the changes (markdown body).
- Re-check `git status` afterwards to confirm everything intended is staged and nothing else is.
- Do not skip linting or pre-commit errors that block the commit — fix them. **Never** use `--no-verify` when committing or pushing.

### 5. Verify Before Push — scoped

- Run the **scoped** gates for the packages this branch touched (`./test -p <pkg>`,
  `scripts/bazel-lint.sh //packages/<pkg>:all`, the single spec or story under change) — never a
  full-workspace run (AGENTS.md § *Verification*). A docs- or skill-only branch has no code gate:
  say so.
- If a scoped gate fails, stop and inform the user. Do not push broken code.

### 6. Wrap, then the readiness gate — always before ready

List what this branch's own commits added to the working-document directories:

```bash
git diff --name-only --diff-filter=A "origin/<detected-base>"...HEAD -- 'docs/dev/1-WIP/*' 'docs/ft/*/1-WIP/*'
```

| The branch carries | `/pr` does |
|---|---|
| Nothing listed | The ad-hoc path: step 7 opens or readies the PR |
| Listed, and the planned scope is developed (every box `[x]` or a deferral recorded in `## Decisions`) | **Runs `/pr-wrap` end to end** under this invocation's tags (on a stack branch its step 8 readies the PR itself), then step 7 for anything it left draft |
| Listed, and scope is still open | **⛔ Needs you** — names the open items, with *a) finish them (`/green`)* · *b) `/draft-pr` to share the work as a draft*. Readies nothing |

**Readiness gate — immediately before the PR goes ready**, on every path: re-run the `git diff`
above; it must list nothing still present in the tree. A leftover readies nothing and halts ⛔ —
never delete or move a `1-WIP/` file to pass it; only the wrap removes them. Inherited parent
documents never count — they are their own PR's to wrap.

### 7. Push and take the PR to ready

- Push the branch: `git push -u origin <branch-name>` (first push) or `git push`. **If the local
  branch has diverged** from its remote tracking branch, find out why first (never overwrite commits
  you did not make), then push with `git push --force-with-lease=<branch>:<expected-sha>` and record it. **Never** `--force` to `master`/`main`, never `--no-verify`.
- **Title** (under 70 characters): what the branch delivers, never a phase (`red`, `stubs`, `WIP`).
  **On a stack branch**, close it with the stack group — `<type>(<scope>): <what this PR delivers>
  (#<stack-slug> K/N)`. The title becomes the squash-merge commit on `master`; see the `pr-stack` skill.
- **Body — rewritten whole, so it says where the branch stands now**, never patched onto a draft's
  planning-time body: what the branch delivers; what changed per package when more than one; a test
  plan listing the verification that ran **before the wrap**, each `[x]` with its result (or *none —
  docs only*). **No post-wrap item** — no "Whole-workspace health — CI", merge, deploy or manual
  operator check; those go in your report (`/wrap-context-docs` § *Checklists end at the wrap*).
  When the branch had its own changeset, its `## Progress` section (captured **before** the wrap
  deletes it, between the `changeset-checklist` markers). Anything still open is marked ❌ / ⚠️,
  never dropped. The attribution line last.
- Then, by what exists (`gh pr list --head <branch> --state open --json number,isDraft`):
  - **No PR** → `gh pr create --base <detected-base> --head <branch> --title … --body-file …` (no `--draft`).
  - **A draft** → replace title and body with `gh api -X PATCH repos/<owner>/<repo>/pulls/<N> -f title=… -F body=@…`
    (not `gh pr edit`, which fails silently here), then `gh pr ready <N>` — this PR only, never
    another node of the stack.
  - **Already ready** → replace title and body the same way.
- **In a stack**: once the PR exists, **re-register the stack** — `gh stack link --base master <prs…>`,
  bottom to top, additive.
- **Confirm**: `gh pr view <N> --json isDraft -q .isDraft` must print `false`, and the body must not
  still read as a draft:
  ```bash
  gh pr view <N> --json body -q .body \
    | grep -inE '^ *- \[ \] |(^|[^-/[:alnum:]])WIP([^[:alnum:]]|$)|checks? skipped|(red|green) phase|failing tests'   # must print nothing
  ```
  A hit means rewrite the body, never ignore it.
- `gh pr ready` starts CI (drafts are not built). Do not wait on it — report that it is running
  and how to read it (`scripts/ci-status.sh <N>`).

## Output

- PR URL
- The detected base branch and whether this PR is part of a stack (with the parent PR number)
- ✅ ready for review — opened ready | draft → ready | already ready — and which working docs were wrapped first (or ⛔ the reason, with the PR unchanged)
- Summary of what was included
- Any files that were intentionally excluded and why
