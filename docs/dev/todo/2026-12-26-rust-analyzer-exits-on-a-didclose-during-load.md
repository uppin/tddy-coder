# 2026-12-26 — rust-analyzer exits on a `didClose`, during its load, of a document not on disk

**Category:** Upstream defect (worked around in the engine)
**Source:** `#bazel-only-rust` 4/16 (PR #1404), `move_facades_acceptance` under Bazel

## What happens

rust-analyzer 1.94.1 (`e408947 2026-03-25`) panics and exits 101:

    thread 'LspServer' panicked at src/tools/rust-analyzer/crates/base-db/src/lib.rs:175:21:
    Unable to get `FileSourceRootInput` with `vfs::FileId` (FileId(N)); this is a bug

This is [rust-lang/rust-analyzer issue 19406](https://github.com/rust-lang/rust-analyzer/issues/19406), open since
2025-03-21, where no maintainer has reproduced it.

## The measured trigger

A `textDocument/didClose` that reaches the server during its initial load, for a document that is then not on disk.
Ten runs of each, on a two-crate fixture, Linux x86_64:

| Sent after `rustAnalyzer/Roots Scanned` begins | Exits |
|---|---|
| `didOpen`, `didClose`, then the file is renamed | 10 of 10 |
| `didOpen` and `didClose` of a file that was never written | 10 of 10 |
| `didOpen`, then the file is renamed, no `didClose` | 0 of 10 |
| `didOpen`, `didClose`, the file left where it is | 0 of 15 |
| the file renamed, never opened | 0 of 16 |
| the first two, once the server has said it is quiescent | 0 of 10 each |

The reading of its sources that fits: the two changes are merged into a `Delete` of a file that no source root was
ever made for, and `FileChange::apply` asks for that root.

## What the engine does about it

`RustBackend::close_opened` holds the closes while the server says it is loading, when an open document is not on disk,
and every move waits for the load before it writes. A crash that happens anyway (another program removes an open file,
or the caller cancels while a close is held) now fails the run at once and says so, and the next request gets a new
server.

## Reproducer

Self-contained; needs a `rust-analyzer` on `PATH` or named as the first argument. With the pinned release, its sysroot
and `rust-src` it printed the panic in 10 of 10 runs; it was not run without them.

```python
#!/usr/bin/env python3
# rust-analyzer exits 101 when a file opened and closed during the initial load is gone from disk.
# usage: python3 -I repro.py [path to rust-analyzer]
import json, os, select, subprocess, sys, tempfile

root = tempfile.mkdtemp()
def write(path, text):
    os.makedirs(os.path.dirname(os.path.join(root, path)), exist_ok=True)
    open(os.path.join(root, path), "w").write(text)
write("Cargo.toml", '[package]\nname = "p"\nversion = "0.0.0"\nedition = "2021"\n')
write("src/lib.rs", "pub mod beta;\n")
write("src/beta.rs", "pub fn two() -> u32 {\n    2\n}\n")
beta = os.path.join(root, "src/beta.rs")
uri = "file://" + beta

err = tempfile.TemporaryFile()
server = subprocess.Popen(sys.argv[1:2] or ["rust-analyzer"], cwd=root,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=err)
buf = b""

def send(message):
    body = json.dumps(dict(message, jsonrpc="2.0")).encode()
    server.stdin.write(b"Content-Length: %d\r\n\r\n" % len(body) + body)
    server.stdin.flush()

def read_until(wanted, seconds=60):
    """Answer the server's requests until a message satisfies `wanted`, or it exits or goes quiet."""
    global buf
    while True:
        while b"\r\n\r\n" in buf:
            head, rest = buf.split(b"\r\n\r\n", 1)
            size = int(head.split(b"Content-Length:")[1].split()[0])
            if len(rest) < size:
                break
            message, buf = json.loads(rest[:size]), rest[size:]
            if "method" in message and "id" in message:
                send({"id": message["id"], "result": None})
            if wanted(message):
                return True
        if not select.select([server.stdout], [], [], seconds)[0]:
            return False
        data = os.read(server.stdout.fileno(), 65536)
        if not data:
            return False
        buf += data

send({"id": 1, "method": "initialize", "params": {"processId": None, "rootUri": "file://" + root,
      "capabilities": {"window": {"workDoneProgress": True}}}})
read_until(lambda m: m.get("id") == 1 and "method" not in m)
send({"method": "initialized", "params": {}})
# The window: after the file set starts loading, before the server has processed any of it.
read_until(lambda m: m.get("method") == "$/progress" and m["params"]["token"] == "rustAnalyzer/Roots Scanned")
send({"method": "textDocument/didOpen", "params": {"textDocument": {
      "uri": uri, "languageId": "rust", "version": 1, "text": open(beta).read()}}})
send({"id": 2, "method": "textDocument/documentSymbol", "params": {"textDocument": {"uri": uri}}})
read_until(lambda m: m.get("id") == 2 and "method" not in m)
send({"method": "textDocument/didClose", "params": {"textDocument": {"uri": uri}}})
os.rename(beta, os.path.join(root, "src/gamma.rs"))
read_until(lambda m: False, seconds=3)

status = server.poll()
server.kill()
err.seek(0)
panic = [line for line in err.read().decode("utf-8", "replace").splitlines() if "Unable to get" in line]
print("REPRO exit=%s %s" % (status, panic[0] if panic else "no panic"))
```

## Upstream

Nothing has been posted: that is the operator's call. What issue 19406 lacks is a deterministic reproducer, which the
script above is. A maintainer has said on that issue that rust-analyzer's `AI_POLICY.md` forbids an AI-written
analysis, so a person has to write the comment in their own words.

## What would close it

A pinned rust-analyzer that survives the script. Then the held close can go.
