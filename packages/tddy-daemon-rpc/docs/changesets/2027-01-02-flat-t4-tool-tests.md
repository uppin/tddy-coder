# 2027-01-02 — The suites that run real tools have a part of their own

**Type:** Refactor (tests only)

`whole/tool-tests` holds the suites that run real exec tools (`#flat-t4` 85c1). `test_util::test_service` and
`TestDaemon::from_host` give a host no exec tools; `test_service_with_tools` takes them. See
[architecture.md](../architecture.md).
