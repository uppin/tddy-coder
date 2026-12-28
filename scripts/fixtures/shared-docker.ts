import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/**
 * A stand-in Docker that keeps its containers, so that several runs can share it as they share the host's daemon. As
 * Docker does, it refuses a name that is in use and a published port that is held, and it leaves the container of a
 * failed start behind. With it comes a `curl` that finds a server up exactly when a running container publishes its port.
 */
export type SharedDocker = {
  /** The directory that holds `docker` and `curl`, for the front of `PATH`. */
  bin: string;
  /** The ids of all containers, the ones that never started included. */
  containers: () => string[];
  /** The ids of the running containers. */
  running: () => string[];
  /** The ports the running container publishes. */
  portsOf: (id: string) => string[];
  /** The next start finds one of its ports held by a program outside Docker. */
  refuseNextStart: () => void;
};

export function aSharedDocker(): SharedDocker {
  const bin = mkdtempSync(join(tmpdir(), "shared-docker-"));
  const state = join(bin, "containers");
  mkdirSync(state);

  const docker = `#!/bin/bash
until mkdir '${bin}/lock' 2>/dev/null; do sleep 0.01; done; trap "rmdir '${bin}/lock'" EXIT # one at a time, as the daemon
cd '${state}' || exit 125
by_ref() { for d in *; do [ -d "$d" ] && { [ "$d" = "$1" ] || [ "$(cat "$d/name")" = "$1" ]; } && { echo "$d"; return 0; }; done; return 1; }
create() {
  local name="" ports=() id
  while [ $# -gt 0 ]; do case "$1" in
    --name) name="$2"; shift 2 ;;
    -p) ports+=("\${2%%:*}"); shift 2 ;;
    *) shift ;;
  esac; done
  if [ -n "$name" ] && by_ref "$name" >/dev/null; then
    echo "docker: Error response from daemon: Conflict. The container name \\"/$name\\" is already in use." >&2; exit 125
  fi
  id="$(od -An -N16 -tx1 /dev/urandom | tr -d ' \\n')"
  mkdir "$id"; echo "$name" > "$id/name"; printf '%s\\n' "\${ports[@]}" > "$id/ports"; echo "$id"
}
start() {
  local id port other; id="$(by_ref "$1")" || { echo "Error: No such container: $1" >&2; exit 1; }
  for port in $(cat "$id/ports"); do
    for other in */running; do
      [ -e "$other" ] && grep -qx "$port" "\${other%/running}/ports" && { echo "Bind for 0.0.0.0:$port failed: port is already allocated" >&2; exit 1; }
    done
  done
  rm '${bin}/refuse' 2>/dev/null && { echo "failed to bind host port 0.0.0.0:$port: address already in use" >&2; exit 1; }
  touch "$id/running"
}
command="$1"; shift
case "$command" in
  create) create "$@" ;;
  run) id="$(create "$@")" || exit $?; ( start "$id" ) || exit 125; echo "$id" ;;
  start) start "$1" ;;
  rm)
    [ "$1" = "-f" ] && shift
    id="$(by_ref "$1")" || { echo "Error response from daemon: No such container: $1" >&2; exit 1; }
    rm -r "$id" ;;
  *) ;;
esac
`;
  const curl = `#!/bin/bash
for a in "$@"; do case "$a" in http://*) port="\${a#http://*:}"; port="\${port%%/*}" ;; esac; done
for running in '${state}'/*/running; do [ -e "$running" ] && grep -qx "$port" "\${running%/running}/ports" && exit 0; done
exit 7
`;
  for (const [name, script] of Object.entries({ docker, curl })) {
    writeFileSync(join(bin, name), script);
    chmodSync(join(bin, name), 0o755);
  }

  const containers = () => readdirSync(state).sort();
  return {
    bin,
    containers,
    running: () => containers().filter((id) => existsSync(join(state, id, "running"))),
    portsOf: (id) => readFileSync(join(state, id, "ports"), "utf8").trim().split("\n"),
    refuseNextStart: () => writeFileSync(join(bin, "refuse"), ""),
  };
}
