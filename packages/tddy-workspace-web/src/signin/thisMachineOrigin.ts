/**
 * Whether a page at `origin` runs on the daemon's own machine.
 *
 * The daemon accepts a credential passphrase only from this machine (`#vault-prompt` 1/5): over
 * Tddy Desktop's in-process bridge, or a loopback connection no proxy relayed. A page opened at a
 * LAN address would send the passphrase across the network in plain http, so it is told where to
 * type it instead of being given a field the daemon would refuse.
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
