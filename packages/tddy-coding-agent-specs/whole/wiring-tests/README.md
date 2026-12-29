# tddy-coding-agent-specs wiring tests

Suites that render a spec through the real stream adapters of `tddy-agent-backend`, or read a
route through its real route bodies — implementations the specs crate's own tests may not
depend on now that it takes the adapters as ports (#flat-t4 18).

## Testing

```bash
scripts/bazel-run.sh test //packages/tddy-coding-agent-specs/whole/wiring-tests:all
```
