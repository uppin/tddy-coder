# 2026-12-13 — Install and probe host launch scripts

- Any project-home session has two tools over its hosts roster:
  `InstallHostLaunchScripts` (copy the host's cached launch scripts into
  `~/.tddy/bin` on that host, make them executable, run the start script's
  `--probe`, and answer the installed scripts with the probe's output) and
  `ProbeHostLaunchScripts` (run only the installed start script's `--probe`
  and answer its output).
- The probe starts no agent, clones nothing and creates no worktree: a script
  is proven on the actual host before any session depends on it. Installing
  for a host with no cached scripts fails and writes nothing; each script
  records the hash of its installed copy, so a changed script reads
  not-installed until it is installed again.
- Like every other host tool, each names a host on the caller's own roster or
  is refused.

(#1236, `#host-launch` 2/5)
