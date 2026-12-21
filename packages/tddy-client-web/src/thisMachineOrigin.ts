/**
 * Whether a page at `origin` runs on the daemon's own machine.
 *
 * A secret taken over the local link only (`#vault-prompt`: the credential vault passphrase in
 * node 1/5, an operator prompt's plaintext answer in node 2/5) is refused from anywhere else: over
 * Tddy Desktop's in-process bridge, or a loopback connection no proxy relayed. A page opened at a
 * LAN address would send the secret across the network in plain http, so it is told where to type
 * it instead of being given a field the daemon would refuse.
 *
 * Loopback origins: `localhost` and any `*.localhost` name (Tauri's `tauri://localhost` and
 * `http://tauri.localhost` among them), `127.0.0.0/8`, and `[::1]`.
 */
export function isThisMachineOrigin(origin: string): boolean {
  let hostname: string;
  try {
    hostname = new URL(origin).hostname.toLowerCase();
  } catch {
    return false;
  }
  if (hostname === "localhost" || hostname.endsWith(".localhost")) return true;
  if (hostname === "::1" || hostname === "[::1]") return true;
  const parts = hostname.split(".");
  return (
    parts.length === 4 && parts[0] === "127" && parts.every((part) => /^\d{1,3}$/.test(part))
  );
}
