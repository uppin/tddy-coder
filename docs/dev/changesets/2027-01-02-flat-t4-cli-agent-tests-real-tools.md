---
Date: 2027-01-02
Feature: flat-t4-cli-agent-tests-real-tools
---

## `tddy-session-lifecycle`'s `cli-agent-tests` part compiles again

`master` `fa0df7261` did not build it. #1732 made the shared fixture `tests/session_tools/fixture.rs` give a
host either the tool engine's ports (feature `real-tools`) or doubles, and #45b had created
`whole/cli-agent-tests`, which includes that fixture, with neither. The two were never built together before
they landed. The part now has `real-tools` and names `tddy-tool-engine`, as its sibling parts do. Its 13
suites and their test names are unchanged.
