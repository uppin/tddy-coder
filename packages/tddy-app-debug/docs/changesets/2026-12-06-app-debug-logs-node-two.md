# 2026-12-06 — n2 `logs`: the request pump and the answer path

**Type:** Feature

`RequestPump` (`src/pump.rs`) is the only path by which the daemon asks an attached window
something and waits for its answer (`#app-debug` n2; eval and state/DOM reuse it later): a window
is open on the pump from the moment its attach stream is handed back — `attach_window` drains the
registry's stream into a fresh channel the page reads, the pump pushes its requests onto that
channel, and the stream's end closes the window's route and fails its pending requests at once.

- `send(Outgoing)` admits a request (window open, the session under its rate, the queue under its
  bound — 10 s deadline, 16 pending per window, 10 requests per session per second), mints a
  unique `request_id` (wall-clock millis + process-wide counter, like audit ids), pushes the
  `Request` frame through the window's sink and waits for the matching answer. A deadline is
  refused `unavailable` ("timed out") and audited `timed_out` under the call's `audit_id`; the
  pump audits every refusal it produces itself, exactly once.
- `answer(window_id, request_id, answer)` accepts an answer once and only from the window the
  request went to — another window's answer is `permission_denied`, an unknown or already-answered
  id is `not_found`.
- `pending(window_id)` reports a window's unanswered count.

`AppDebugServiceImpl::answer_request` delivers a page's answer — user token only, agent refused,
the pump's own refusals mapped to statuses without a second audit record. All state sits behind
one `Mutex` whose critical sections never await; waiting happens on a per-request `oneshot`.
Tests: `tests/request_pump.rs` (deadline, bounds, single use) and the `pump.rs` unit module
(not-found, close, rate, minted ids), every refusal asserting its audit record.
