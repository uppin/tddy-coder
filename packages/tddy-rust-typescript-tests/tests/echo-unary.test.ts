/**
 * ConnectRPC integration tests for EchoService.Echo (unary).
 *
 * Auto-starts tddy-coder with web server if not already running.
 * Set CONNECTRPC_BASE_URL=http://127.0.0.1:PORT/rpc to use an existing server.
 */

import { createConnectTransport } from "@connectrpc/connect-node";
import { createClient } from "@connectrpc/connect";
import { create } from "@bufbuild/protobuf";
import { EchoService, EchoRequestSchema } from "../gen/test/echo_service_pb";
import { spawn, type ChildProcess } from "child_process";
import * as fs from "fs";
import * as net from "net";
import * as os from "os";
import * as path from "path";
import { fileURLToPath } from "url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "../../..");

function findBinary(): string {
  // CI stages the workspace binaries into TDDY_WORKSPACE_BIN_DIR; a local run finds them in the
  // checkout's debug output (what a bare `cargo build` produces).
  const binDir = process.env.TDDY_WORKSPACE_BIN_DIR ?? `${repoRoot}/target/debug`;
  const coder = path.join(binDir, "tddy-coder");
  if (!fs.existsSync(coder)) {
    throw new Error("tddy-coder binary not found. Run: cargo build -p tddy-coder-cli");
  }
  return coder;
}

function findWebBundle(): string {
  const dist = path.join(repoRoot, "packages/tddy-web/dist");
  if (fs.existsSync(dist)) return dist;
  throw new Error("Web bundle not found. Run: bun run build");
}

/** Ask the OS for a free TCP port (bind :0, read it, release). Avoids hardcoded-port collisions. */
async function getFreePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.once("error", reject);
    srv.listen(0, "127.0.0.1", () => {
      const addr = srv.address();
      const port = typeof addr === "object" && addr ? addr.port : 0;
      srv.close(() => resolve(port));
    });
  });
}

const PORT = await getFreePort();
const baseUrl = process.env.CONNECTRPC_BASE_URL ?? `http://127.0.0.1:${PORT}/rpc`;
const externalServer = !!process.env.CONNECTRPC_BASE_URL;

let serverProcess: ChildProcess | null = null;
/** The server's output, quoted when it fails to come up so the cause is in the test failure. */
let serverOutput = "";
let serverExit: string | null = null;
/** The daemon's data dir: `--daemon` redirects its stderr to `sessions/<id>/logs/daemon_stderr.log` under it. */
const dataDir = fs.mkdtempSync(path.join(os.tmpdir(), "tddy-echo-unary-"));

function daemonLogs(): string {
  const sessions = path.join(dataDir, "sessions");
  if (!fs.existsSync(sessions)) return "";
  return fs
    .readdirSync(sessions)
    .map((id) => path.join(sessions, id, "logs", "daemon_stderr.log"))
    .filter((log) => fs.existsSync(log))
    .map((log) => `\n--- ${log} ---\n${fs.readFileSync(log, "utf8").slice(-8000)}`)
    .join("");
}

function serverDiagnostics(): string {
  const output = serverOutput ? `\n--- tddy-coder output ---\n${serverOutput}` : "";
  return output + daemonLogs();
}

async function waitForServer(url: string, timeoutMs = 10000): Promise<void> {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    if (serverExit !== null) {
      throw new Error(`tddy-coder exited (${serverExit}) before serving ${url}${serverDiagnostics()}`);
    }
    try {
      const r = await fetch(url.replace("/rpc", "/"));
      if (r.ok) return;
    } catch {}
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error(`Server not ready at ${url} within ${timeoutMs}ms${serverDiagnostics()}`);
}

beforeAll(async () => {
  if (externalServer) return;

  const binaryPath = findBinary();
  const webBundlePath = findWebBundle();

  serverProcess = spawn(binaryPath, [
    "--daemon",
    // A kernel-picked gRPC port: without `--grpc` the daemon binds the fixed 0.0.0.0:50051, which
    // any other socket on the host may hold — the daemon then exits 1 with "bind gRPC port".
    "--grpc", "0",
    "--web-port", String(PORT),
    "--web-host", "127.0.0.1",
    "--web-bundle-path", webBundlePath,
    "--tddy-data-dir", dataDir,
    // EchoService needs no coding agent; the default (claude) would require claude and tddy-tools on PATH.
    "--agent", "stub",
  ], {
    stdio: ["ignore", "pipe", "pipe"],
    cwd: repoRoot,
    env: { ...process.env, RUST_LOG: "warn" },
  });

  const record = (chunk: Buffer) => {
    serverOutput = (serverOutput + chunk.toString()).slice(-8000);
  };
  serverProcess.stderr?.on("data", record);
  serverProcess.stdout?.on("data", record);
  // `close`, not `exit`: it fires after stdout and stderr end, so the output is complete when quoted.
  serverProcess.on("close", (code, signal) => {
    serverExit = signal ?? `code ${code}`;
  });

  await waitForServer(baseUrl);
  // Spawning tddy-coder and waiting for its web server outlasts bun's 5 s hook default on a cold runner.
}, 60_000);

afterAll(() => {
  if (serverProcess) {
    serverProcess.kill("SIGTERM");
    serverProcess = null;
  }
  fs.rmSync(dataDir, { recursive: true, force: true });
});

const transport = createConnectTransport({
  baseUrl,
  httpVersion: "1.1",
  useBinaryFormat: true,
});

const client = createClient(EchoService, transport);

describe("EchoService.Echo (unary)", () => {
  test("echoes message", async () => {
    const res = await client.echo(create(EchoRequestSchema, { message: "hello" }));
    expect(res.message).toBe("hello");
    expect(typeof res.timestamp).toBe("bigint");
  });
});
