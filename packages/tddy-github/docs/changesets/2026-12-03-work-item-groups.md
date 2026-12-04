# 2026-12-03 — Registered GitHub stacks read over REST

**Type:** Feature
**PR:** [#1107](https://github.com/uppin/tddy-coder/pull/1107) (`#pr-groups` 1/5)

`stacks.rs` reads the PR stacks `gh stack link` registers on GitHub — distinct from `gh_stack`,
which reads the host's local `gh stack` tracking:

- `GithubStack { number, base_ref, open, pulls: Vec<StackPull> }`, pulls **bottom first** as GitHub
  lists them; `StackPull { number, head_branch, head_sha, url }`.
- The `GithubStackApi` trait: `get_stack(number)` (a stack that does not exist is an error naming
  it) and `stack_of_pr(pull_number)` (`None` when the PR is in no registered stack).
- `parse_stack` / `parse_stack_list` over the REST bodies. A body that is not a stack (GitHub's 404
  JSON among them) is refused, not defaulted.
- `RealGithubPrApi` implements the trait over `curl_github_get_json_with_token` with the project
  account's token, as every other read here does.

The fixture `tests/fixtures/stack_1105.json` is a real `GET repos/uppin/tddy-coder/stacks/1105`
answer (2026-12-03), trimmed to the fields read; `tests/github_stack_read.rs` drives the parser
against it.
