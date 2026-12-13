# Initial discovery — host-launch worktree overlay (n5)

## Exploration 1 — whole work

See the whole-work conclusions. Worktrees on a target are created by the
launch path in `packages/tddy-agent-launch` (`cli_session_worktree.rs` and the
worktree operation modules), and node 3's manifest is the one payload that
already reaches the start script for every new worktree.

## Exploration 2 — node seams

- Repository key: the clone URL normalised (scheme and `.git` stripped,
  host and path lower-cased), so two sessions of one repository share a set
  and two repositories never do. The exact normalisation is pinned by tests
  in this node.
- The host start script owns the overlay install: it writes only under the
  worktree it was given, marks the files executable and reports the overlay
  in its result line, so the daemon can name what was installed.
- `PATH` order is worktree bin, then `~/.tddy/bin`, then the inherited path.
