# 2027-01-02 — The `gh` port carries the conditional read

**Type:** Refactor (#1733, `#flat-t4` 24d)

- `HostGithubCli` (`api/github_cli.rs`) has `api_with_headers`, which the session host's trunk watch asks with, and
  is implemented for `Arc<T>`, so a shared port can be passed where a `gh` is wanted.
