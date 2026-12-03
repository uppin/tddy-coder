# 2026-12-03 — A session's target records whether the operator's agent is forwarded to it

**Type:** Feature

Node 1 of `#target-key` (PR #1102). `SessionTarget::{Ssh, Coder}` each carry `forward_agent` —
serde default `false`, and `false` is never written, so a record from before the choice existed
reads as not forwarding. `forwarding_agent(bool)` sets it, `forwards_agent()` reads it; naming a
Coder workspace's agent keeps the choice.
