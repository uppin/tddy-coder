# 2026-12-28 — A failed LiveKit start leaves no container

**Type:** Bug Fix (test infrastructure)

`LiveKitTestkit::start()` left a container in the state "created" when Docker could not start it, for
example because its host port was taken. testcontainers removes a container only after it has started
it. The testkit now names each container after its port (`testkit-livekit-<port>-…`), removes it by
that name when the start fails, and returns the start's error. The start runs once, as before.

`LiveKitTestkit::start_on(HostPorts)` starts a server on given ports, so that a test can hold one.
