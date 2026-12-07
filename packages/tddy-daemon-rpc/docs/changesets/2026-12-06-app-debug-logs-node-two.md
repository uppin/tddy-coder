# 2026-12-06 — n2 `logs`: the app-debug arm dispatches the log tools through the pump

**Type:** Feature

`exec_tool/app_debug.rs` extends n1's arm for the three log tools (`#app-debug` n2):

- A log tool's `window_id` argument is read before the gate decides, so gate condition 6 (the
  window belongs to the session's OS user) weighs the call's real target; a malformed call —
  unparsable JSON, a missing or empty `window_id` — is refused `invalid_argument` ahead of the
  gate, unaudited.
- A `SetLogLevel` call naming neither a string `mask` nor `reset: true`, or a mask with a
  namespace outside `tddy:*`, is refused `invalid_argument` after admission — audited via the
  gate's `finish` (`refused`), and the request never reaches the window. Agent-supplied arguments
  are parsed strictly: no silent coercion of a wrong-typed `cursor` or `limit`.
- The admitted call is answered through the port's dispatch, which sends the log question through
  `tddy-app-debug`'s request pump and turns the page's answer (`LogLines`, `LogLevel`) into the
  tool's JSON result under the admission's audit id; `Answer::Error` becomes the tool's error; a
  pump refusal is returned bare — the pump audited it.

`stream_execute_tool` gains no lines.
