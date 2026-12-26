# 2026-12-25 — Libraries take their stdio framing from whoever wires them

The contract part `tddy-stdio-contract` holds `StdioFraming`, the port that hosts a service on a duplex byte channel.
`tddy-agent-launch`, `tddy-cli-sessions`, `tddy-coder`, `tddy-daemon-kernel`, `tddy-daemon-sandbox`,
`tddy-session-tool-client`, `tddy-toolcall`, `tddy-tools` and the tests of `tddy-workflow-recipes` take it from their
caller or from the framing their binary installed, instead of depending on `tddy-stdio`, so nine flat-dependency
allowlist rows are gone (`P423`, `P435`, `P444`, `P456`, `P467`, `P543`, `P563`, `P566`, `T69`: 576 → 568 `P` rows,
56 → 55 `T` rows).

The wire and every command behave as before.
