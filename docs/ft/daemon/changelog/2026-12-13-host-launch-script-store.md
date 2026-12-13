# 2026-12-13 — Host launch script tools

- Any project-home session has three tools over its hosts roster:
  `PutHostLaunchScript` (cache a named bash script for a host, replacing any
  script of the same file name), `GetHostLaunchScripts` (read the host's
  cached scripts, each with its SHA-256; a host with none answers an empty
  set) and `GetHostLaunchScriptExample` (the shipped bash starting point for
  the host's kind, with a `--probe` check to tailor from).
- Like every other host tool, each names a host on the caller's own roster or
  is refused. The examples carry no host name, token or path from a real
  machine. Nothing is installed on any target by this change — installing and
  probing come later in the stack.

(#1235, `#host-launch` 1/5)
