// The port of a component run (bazel/web-component-driver.mjs), claimed for as long as the run lives.
//
// Several runs share one machine. When the port of a run is taken, Vite moves to the next one, but
// Cypress goes on waiting at the first until the test times out. So a port that is found free and
// released is not enough: another run can take it before Vite does.
//
// A run therefore holds the odd port beside its own, the even one, until it ends. No other run takes a
// port whose neighbour is held. The range lies below the ports that Linux and macOS hand out by
// themselves (from 32768 and 49152), so no other program is given one by chance.

import { createServer } from "node:net";

const FIRST = 20000;
const PAIRS = 5000;

/** Listens on `port`; null when it is taken. */
function listen(port) {
  return new Promise((resolve, reject) => {
    const server = createServer();
    server.once("error", (error) => (error.code === "EADDRINUSE" ? resolve(null) : reject(error)));
    server.listen(port, "127.0.0.1", () => resolve(server));
  });
}

const close = (server) => new Promise((resolve) => server.close(resolve));

/** Claims a port, from the pair number `start` on. `release` gives it back; the end of the process does too. */
export async function claimPort(start = Math.floor(Math.random() * PAIRS)) {
  for (let tried = 0; tried < PAIRS; tried++) {
    const port = FIRST + 2 * ((start + tried) % PAIRS);
    const claim = await listen(port + 1);
    if (claim === null) continue;
    const own = await listen(port);
    if (own !== null) {
      await close(own);
      return { port, release: () => close(claim) };
    }
    await close(claim);
  }
  throw new Error("web-component-port: no free port");
}
