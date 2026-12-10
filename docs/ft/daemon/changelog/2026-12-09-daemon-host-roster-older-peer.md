# 2026-12-09 — A daemon whose build predates the hosts roster lists as an older daemon, never unreachable

- A daemon-kind entry on a session's hosts roster whose daemon's build predates the
  roster's disk probe (`GetHostDisk`, #1123) no longer reads "unreachable — NOT_FOUND:
  Unknown method: GetHostDisk". The daemon answers — the roster now tells that refusal
  apart and shows the host as **reachable**, with an explicit **"older daemon — update
  it to see disk"** note where the free-disk reading would be.
- Every other refusal to measure a daemon host's disk still reads as unreachable, in the
  status's own words. Once the daemon is updated, the next probe measures its disk and
  the note goes away on its own.
