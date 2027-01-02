# 2027-01-02 — the host is given its exec tools and its demo VM service (#flat-t4 79)

`with_session_tools` takes the `SessionTools` of `tddy-tool-engine/api`; without it a tool outside a jail is
refused by name and a jail's listing is `FAILED_PRECONDITION`. `with_demo_vm` takes the
`demo_vm.DemoVmService` the daemon built; without it every call of that service is `FAILED_PRECONDITION`.
`tddy-tool-engine` and `tddy-demo-vm-service` are no longer dependencies. Gone from the public surface:
`demo_vm_service_state()`, `DemoVmServiceImpl`, `activity_hub`, `tool_engine` and `tool_call_log`.
