# 2027-01-02 — The exit status is read after the stream ended

**Type:** Fix

A clone could fail with `could not send to the daemon: channel closed` although the daemon had served all
of it. git closes its stdin once it has the pack, which is also when the daemon reports the exit status
and ends the stream. When the relay took git's closed stdin first, it could not send it and gave up, with
the exit status unread.

`relay_over_duplex` now stops sending when the stream takes no more, and reads on to what the stream
ended with: the exit status, the error it failed with, or nothing. `RelayError::Send` is gone: it named
the closed channel and hid which of these it was.
