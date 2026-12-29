# 2026-12-28 — The discovery I/O goes behind ports

**Type:** Refactor

- The crate's `:api` gains four ports beside the vocabulary: `ChatCompletions` (with
  `ChatCompletionsFactory`, keyed by base URL, credential and transport budget), `AgentDefSource`,
  `HarnessProfileSource` and `AgentWarmup`. The implementations stay in this crate
  (`OpenAiClient`, `DirectoryAgentDefs`, `DirectoryHarnessProfiles`, `WarmupProbes`); callers edge
  the interface alone.
- The canonical directory readers ship **in the `:api`** as the ports' provided implementations,
  pure over the filesystem port, so a caller (and its tests) can hold the real reading without
  depending on the implementation.
- The unwired defaults refuse: `NoHarnessProfiles` answers
  `HarnessProfileSourceError::NotWired` (the port now returns `Result`, the canonical read as its
  default impl) and `NoAgentWarmup` refuses a start that names seeded agents — an empty list read
  exactly like "this name is no profile", and a waved-through roster is the stall the gate exists
  to catch, so an unwired host refuses with the wiring named instead of answering with a made-up
  value. Every host that serves starts wires the ports; the composition roots do.
- Allowlist rows `P5`, `P15`, `P78` and `P211` — the callers' edges into this crate — are cut
  with their `MAY_STAY` lines; the callers now reach this crate through the interface, and the
  guard is green without the rows.
- No behaviour change: every suite kept its assertions; the wire-level assertions the callers
  used to make against a real endpoint (the bearer header, the transport budget cutting a stalled
  provider off) moved to the OpenAI client's and the specialized backend's own tests here, which
  own them, with the same expected values.

Node p14 of `#flat-ports` (#1486).
