# 2027-01-01 — A target session's hook relay is always followed, and says when it is not

**Type:** Fix (`tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-session-activity`,
`tddy-daemon-kernel`, `tddy-daemon-rpc`, `tddy-telegram-control`, `tddy-tool-engine`,
`tddy-automations`)

On 2027-01-01 two sessions on a Coder workspace stopped reaching their orchestrator for hours.
`tddy-tools send` on the target appended to the session's hook log and exited 0, and nothing
carried those lines to the daemon. There were three faults, and none of them said anything:

- **Only the startup pass started a re-attached main's follower.** A client's first stream
  re-attached the main (`TmuxMainReattach::attach`) with no follower: after a client exit whose
  target could not be asked, after a restart, and after a vault that was locked at startup was
  opened. Now `attach` starts the follower after every `Reattached` of a target main, unless one
  already reads the log. A follower that cannot be started is published as
  `HookRelayHealth::NotFollowed`.
- **A client exit whose target could not be asked stopped the followers.** That exit stopped them
  and tried to remove the log. It now leaves them reading, because "could not ask" is not "gone".
- **A stalled follower was silent.** The streaming follower now keeps each stream's exit status and
  stderr. After three streams in a row deliver nothing, it asks the log's size. A log that grew is
  published as `Stalled`, a target that does not answer as `Unreachable`, and the next delivered
  line as `Resumed`.

The health is published as a new notification source, **`hook_relay`**, on the target session
itself. Every watch of that session matches it whatever kinds it asks for, except the session's
own. It wakes only watches created with `wake_when_idle`, and Telegram skips it.

**Backlog.** When a follower starts or resumes, the bytes already in the log are caught up rather
than replayed:

- Messages are delivered, with the prefix `[late: sent <UTC>] ` when they were sent more than 60 s
  earlier.
- A waiting prompt is not raised when a later hook of the backlog, other than a notification, shows
  the agent moved on. A prompt still pending when the backlog ends is raised.
- The status and activity hooks are folded into the last one.
- One `CaughtUp` summary is published.
