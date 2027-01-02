# 2027-01-02 — The interface holds what other modules name of prompts, desktops, agents and forwarding

**Type:** Refactor (#1719, `#flat-t4` 24b)

- `api/` gained `host_prompts`, `host_keypair`, `host_desktop_targets`, `agent_sockets` and `peer_forwarding`. What does
  I/O or holds state stays in `src/`, which shows the moved names at their old module paths.
- `peer_forwarding` is in the interface because it opens no connection: the common room carries the call, and
  `PeerRouting`, its only implementor, is in the interface already.
