# 2027-01-01 — A server frozen in its load is refused while a request is in flight

**Type:** Fix

- A server that says it is loading and then says nothing new for 10 minutes was refused as stalled only
  between requests. A frozen server answers none, so a run that had one in flight waited for ever. The
  request is now judged by the same rule at each heartbeat, given up, and the run refused as
  `ServerStalled`.
- While a request is in flight the run takes in what the server says, so its heartbeat shows the server's
  current words and a load that keeps narrating is not refused.
