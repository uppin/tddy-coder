import { defineConfig } from "cypress";
import * as fs from "fs";
import * as path from "path";
import { fileURLToPath } from "url";
import { spawn } from "child_process";
import { randomUUID } from "crypto";
import { AccessToken } from "livekit-server-sdk";
import createDebug from "debug";
import { LivekitDockerTestkit } from "./cypress/support/livekitDockerTestkit.js";

const log = createDebug("tddy:livekit-web:echo-server");

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "../..");

const DEV_API_KEY = "devkey";
const DEV_API_SECRET = "secret";

/**
 * The room and the identities of one echo server and its client. Each start has its own, so two specs
 * or two runs that share a LiveKit server never meet in one room.
 */
function newRoom() {
  const id = randomUUID();
  return { roomName: `echo-cypress-test-${id}`, serverIdentity: `server-${id}`, clientIdentity: `client-${id}` };
}

/**
 * The echo server the run starts, named by TDDY_ECHO_SERVER: the Bazel target sets it to the
 * program of the same build, relative to the repository root.
 */
function getEchoServerPath(): string {
  const named = process.env.TDDY_ECHO_SERVER;
  if (!named) {
    throw new Error(
      "TDDY_ECHO_SERVER names no echo server. Run the specs as Bazel tests (scripts/bazel-web-rust.sh), " +
        "or set it to the one scripts/bazel-bins.sh --profile debug --bin examples/echo_server --out <dir> builds"
    );
  }
  const binaryPath = path.resolve(repoRoot, named);
  if (!fs.existsSync(binaryPath)) {
    throw new Error(`Echo server binary not found at ${binaryPath} (TDDY_ECHO_SERVER=${named})`);
  }
  return binaryPath;
}

type EchoServer = { url: string; roomName: string; clientToken: string; serverIdentity: string };

const testkit = new LivekitDockerTestkit();

export default defineConfig({
  defaultCommandTimeout: 15000,
  component: {
    devServer: {
      framework: "react",
      bundler: "vite",
    },
    specPattern: "cypress/component/**/*.cy.{ts,tsx}",
    supportFile: "cypress/support/component.ts",
    setupNodeEvents(on, config) {
      let echoServerProcess: ReturnType<typeof spawn> | null = null;

      const stopEchoServer = () => {
        if (echoServerProcess) {
          echoServerProcess.kill("SIGTERM");
          echoServerProcess = null;
        }
      };

      const startEchoServerImpl = async (
        withReflection: boolean
      ): Promise<EchoServer> => {
        const { roomName, serverIdentity, clientIdentity } = newRoom();
        log(`startEchoServer(withReflection=${withReflection}): starting the LiveKit testkit`);
        const wsUrl = await testkit.start();
        log(`testkit ready at ${wsUrl}`);

        const serverToken = new AccessToken(DEV_API_KEY, DEV_API_SECRET, {
          identity: serverIdentity,
        });
        serverToken.addGrant({
          roomJoin: true,
          room: roomName,
          canPublish: true,
          canSubscribe: true,
        });
        const token = await serverToken.toJwt();

        const binaryPath = getEchoServerPath();
        const spawnArgs = ["--url", wsUrl, "--token", token];
        if (withReflection) {
          spawnArgs.push("--reflection");
        }

        return new Promise<EchoServer>(
          (resolve, reject) => {
            log(`spawning ${binaryPath}`);
            echoServerProcess = spawn(binaryPath, spawnArgs, {
              stdio: ["ignore", "pipe", "pipe"],
              env: { ...process.env, RUST_LOG: "info" },
            });

            let stdout = "";
            let resolved = false;
            echoServerProcess.stdout?.on("data", (data) => {
              stdout += data.toString();
              if (stdout.includes("READY") && !resolved) {
                log("echo server printed READY");
                resolved = true;
                clearTimeout(timeout);
                const clientToken = new AccessToken(DEV_API_KEY, DEV_API_SECRET, {
                  identity: clientIdentity,
                });
                clientToken.addGrant({
                  roomJoin: true,
                  room: roomName,
                  canPublish: true,
                  canSubscribe: true,
                });
                clientToken.toJwt().then((clientJwt) => {
                  resolve({
                    url: wsUrl,
                    roomName,
                    clientToken: clientJwt,
                    serverIdentity,
                  });
                });
              }
            });

            echoServerProcess.stderr?.on("data", (data) => {
              const msg = data.toString();
              console.error("[echo_server]", msg);
            });

            echoServerProcess.on("error", reject);

            const timeout = setTimeout(() => {
              if (!resolved) {
                resolved = true;
                reject(new Error("Echo server did not print READY within 10s"));
              }
            }, 10000);
          }
        );
      };

      on("after:run", () => {
        stopEchoServer();
        testkit.stop();
      });

      on("task", {
        log(message: string) {
          console.log(message);
          return null;
        },
        async startEchoServer() {
          return startEchoServerImpl(false);
        },
        async startEchoServerWithReflection() {
          // Same as startEchoServer, but the participant also hosts the gRPC
          // ServerReflection service (echo_server --reflection).
          return startEchoServerImpl(true);
        },
        stopEchoServer() {
          stopEchoServer();
          return null;
        },
        async generateToken(args: { room: string; identity: string }) {
          const token = new AccessToken(DEV_API_KEY, DEV_API_SECRET, {
            identity: args.identity,
          });
          token.addGrant({
            roomJoin: true,
            room: args.room,
            canPublish: true,
            canSubscribe: true,
          });
          return token.toJwt();
        },
      });

      return config;
    },
  },
  video: false,
  screenshotOnRunFailure: false,
});
