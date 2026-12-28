# 2026-12-27 — A remote client that connects late sees the question already asked

With `--grpc`, a client that connected after the workflow had asked a question was not told the question, and waited.
It is now sent the current state when it connects, as clients over stdio and LiveKit already were. See
[gRPC remote control](../grpc-remote-control.md).
