# 2026-12-24 — A blank `users.yaml` while the supervisor runs is a save in progress

The supervisor no longer applies a `users.yaml` that reads blank. A save that truncates and then
writes in place left the file empty for an instant, an empty file reads as an empty mapping, and the
supervisor applied it: every user's socket dropped and the daemon restarted, then the real write
brought them back. The watch now keeps the running mapping, reports nothing and logs a warning; the
write that follows carries the content. To map no users, write `[]`. Start-up is unchanged: a blank
file is still an empty mapping. See [The user mapping](../tddy-supervisor.md#the-user-mapping-usersyaml).
