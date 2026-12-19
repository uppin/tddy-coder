# 2026-12-19 — A forward timeout blames the daemon that was asked, and caller confirmation no longer waits on every peer in turn

- **A forward nobody answers says so plainly:** *forwarding `<service>/<method>` to daemon `<peer>`: no
  answer within N s*. It no longer claims the peer's RPC participant failed.
- **A project-home call forwarded from another host is confirmed quickly.** The daemon that forwarded
  the call is asked first, then every other daemon at once; the first owner row wins. The wait is half the
  forward timeout, so the refusal arrives before the caller gives up, and it names the daemons that did
  not answer.

Feature docs: [project-concept.md](../project-concept.md),
[livekit-peer-discovery.md](../livekit-peer-discovery.md).
