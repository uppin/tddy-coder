# 2027-01-01 — A coding agent's roster row says how its turns run

A session's agent roster (`ListSessionAgents`, `StreamSessionAgents`) now carries each coding agent's
`transport` and `permission_policy`. In a running daemon both were empty. See
[session-agent-roster](../session-agent-roster.md) § Transport and permission policy.
