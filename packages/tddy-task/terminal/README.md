# tddy-task-terminal

The terminal capture of a background task — a **library** part of `tddy-task`: the bounded replay
ring (`TerminalCapture`) that keeps a PTY's most recent output for a late subscriber, the screen
model behind its snapshots, the text grid a tool reads (`TextGrid`, crop, styles), and the
recording of a capture's window on disk (`CaptureRecording`) so a stopped session's history pages
exactly like the live terminal's did. It holds no domain decision and answers no port; the task
interface and the implementation re-export its values at their old paths.
