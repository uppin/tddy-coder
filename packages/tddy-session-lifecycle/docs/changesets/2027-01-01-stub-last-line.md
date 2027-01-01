# 2027-01-01 — Tests read the stub agent's output once all of it is there

**Type:** Bug Fix

`an_ensured_main_is_given_an_owner_only_token_file_holding_its_token` turned `master` red on 557d3bbc4 with "the stub
echoed TDDY_REMOTE_SESSION_TOKEN_FILE of its process environment". The stub `claude` of `tests/project_home_support`
echoes its argv, then the tool server's environment (`ENVDUMP`), then its own (`ENVDUMPENV`). The test waited for the last
`ENVDUMP` line and read an `ENVDUMPENV` one, which a busy host may not have printed yet.

The stub ends with a line of its own, `STUB_ECHOED_ALL`, and every suite that reads what it echoed waits for that line. A
line added to the stub goes before it, so no reader has to change.
