#!/bin/bash
# tddy-tools for a target session (#host-launch 4/5): the agent-facing `send` and
# `monitor` with the installed Tddy Desktop's contract, over this session's hook log
# and worktree message file. Baked in at install time for this session only: two
# sessions never share a copy. Pure bash and coreutils: no python, no jq.
set -uo pipefail
export LC_ALL=C

TDDY_HOOK_TOKEN=__TDDY_SHIM_HOOK_TOKEN__
TDDY_HOOK_LOG=__TDDY_SHIM_HOOK_LOG__
TDDY_MESSAGES_FILE=__TDDY_SHIM_MESSAGES_FILE__
TDDY_OFFSET_FILE="${TDDY_MESSAGES_FILE}.offset"

tddy_fail() {
  printf 'tddy-tools: %s\n' "$1" >&2
  exit "${2:-1}"
}

tddy_usage() {
  printf 'usage: tddy-tools send --to <session-id> [--reply-to <message-id>] [--host <daemon-id>] <text>|-\n' >&2
  printf '       tddy-tools monitor [--once]\n' >&2
  exit 2
}

# Stdin to stdout with JSON string escaping. Backslash, the quote and the short
# escapes first, then whole newlines once slurped, then any other C0 control byte
# is dropped: a raw one would break the hook log's one-line protocol, and the
# daemon parses the payload as JSON either way. Bytes at or above DEL pass through.
tddy_json_escape() {
  sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' -e 's/\r/\\r/g' -e 's//\\b/g' -e 's//\\f/g' | sed ':a;N;$!ba;s/\n/\\n/g' | tr -d '\001-\007\013\016-\037'
}

tddy_escaped() {
  printf '%s' "$1" | tddy_json_escape
}

tddy_send() {
  local to="" reply_to="" host="" text="" text_set=0
  while [ $# -gt 0 ]; do
    case "$1" in
      --to)
        [ $# -ge 2 ] || tddy_usage
        to="$2"
        shift 2
        ;;
      --to=?*)
        to="${1#--to=}"
        shift
        ;;
      --reply-to)
        [ $# -ge 2 ] || tddy_usage
        reply_to="$2"
        shift 2
        ;;
      --reply-to=?*)
        reply_to="${1#--reply-to=}"
        shift
        ;;
      --host)
        [ $# -ge 2 ] || tddy_usage
        host="$2"
        shift 2
        ;;
      --host=?*)
        host="${1#--host=}"
        shift
        ;;
      --)
        shift
        [ $# -eq 1 ] || tddy_usage
        text="$1"
        text_set=1
        shift
        break
        ;;
      -)
        [ "$text_set" -eq 0 ] || tddy_usage
        text="-"
        text_set=1
        shift
        ;;
      -*)
        tddy_usage
        ;;
      *)
        [ "$text_set" -eq 0 ] || tddy_usage
        text="$1"
        text_set=1
        shift
        ;;
    esac
  done
  # The route to the orchestrator is this session's hook log: --host names nothing
  # further on a target, so it is accepted for the Desktop shape and not routed on.
  : "$host"
  [ -n "$to" ] || {
    printf 'tddy-tools send: missing required --to <session-id>\n' >&2
    tddy_usage
  }
  [ "$text_set" -eq 1 ] || tddy_usage
  if [ "$text" = "-" ]; then
    IFS= read -r -d '' text || true
    # A trailing line break is the shell's, not the message's.
    text="${text%$'\n'}"
  fi
  [ -n "$text" ] || tddy_fail "send: the message is empty"
  # Bytes, not characters: at most 8 KiB, as PostSessionMessage holds.
  [ "${#text}" -le 8192 ] || tddy_fail "send: the message is larger than 8 KiB (${#text} bytes)"
  local now message_id payload
  # POSIX `date +%s` scaled to milliseconds: `%N` is GNU's, and any other `date` (macOS's)
  # prints it literally, which broke the JSON answer below. Whole-second resolution.
  now="$(( $(date +%s) * 1000 ))"
  message_id="m-${now}-$$-${RANDOM}${RANDOM}"
  payload="{\"text\":\"$(tddy_escaped "$text")\",\"to_session_id\":\"$(tddy_escaped "$to")\",\"message_id\":\"${message_id}\""
  if [ -n "$reply_to" ]; then
    payload="${payload},\"reply_to\":\"$(tddy_escaped "$reply_to")\""
  fi
  payload="${payload}}"
  # The answer is printed only once the line is on the log: no answer names a
  # message that was never sent.
  printf 'TddyMessage\t%s\t%s\n' "$TDDY_HOOK_TOKEN" "$payload" >>"$TDDY_HOOK_LOG" \
    || tddy_fail "send: cannot append to the hook log at $TDDY_HOOK_LOG"
  printf '{"message_id":"%s","to_session_id":"%s","sent_at_unix_ms":%s}\n' \
    "$message_id" "$(tddy_escaped "$to")" "$now"
}

# Print the message file's lines past the persisted offset, whole lines only, and
# persist the new offset. A torn tail (no newline yet) stays for the next run.
tddy_monitor_print_new() {
  [ -f "$TDDY_MESSAGES_FILE" ] || return 0
  local offset size new_bytes advanced line
  offset="$(cat "$TDDY_OFFSET_FILE" 2>/dev/null || printf '0')"
  case "$offset" in '' | *[!0-9]*) offset=0 ;; esac
  size="$(wc -c <"$TDDY_MESSAGES_FILE")"
  size="${size//[[:space:]]/}"
  case "$size" in '' | *[!0-9]*) return 0 ;; esac
  if [ "$size" -lt "$offset" ]; then
    # The file shrank under a persisted offset: clamp, never repeat.
    printf '%s' "$size" >"$TDDY_OFFSET_FILE"
    return 0
  fi
  new_bytes=$((size - offset))
  [ "$new_bytes" -gt 0 ] || return 0
  advanced=0
  while IFS= read -r line; do
    printf '%s\n' "$line"
    advanced=$((advanced + ${#line} + 1))
  done < <(tail -c +"$((offset + 1))" "$TDDY_MESSAGES_FILE")
  printf '%s' "$((offset + advanced))" >"$TDDY_OFFSET_FILE"
}

tddy_monitor() {
  local once=0
  while [ $# -gt 0 ]; do
    case "$1" in
      --once)
        once=1
        shift
        ;;
      *)
        tddy_usage
        ;;
    esac
  done
  if [ "$once" -eq 1 ]; then
    tddy_monitor_print_new
    return 0
  fi
  while true; do
    tddy_monitor_print_new
    sleep 1
  done
}

# `git-ssh` is not the shim's: it needs the real tddy-tools. Hand the call, verbatim, to the
# next executable `tddy-tools` on PATH that is not this shim's own directory.
tddy_git_ssh() {
  local own_dir dir candidate shim_path="${BASH_SOURCE[0]}"
  # Bash builtins only: PATH on a target may not carry dirname.
  case "$shim_path" in
    */*) own_dir="$(cd -- "${shim_path%/*}" && pwd -P)" ;;
    *) own_dir="$(pwd -P)" ;;
  esac
  local IFS=:
  for dir in $PATH; do
    [ -n "$dir" ] || continue
    [ "$(cd "$dir" 2>/dev/null && pwd -P)" != "$own_dir" ] || continue
    candidate="$dir/tddy-tools"
    if [ -f "$candidate" ] && [ -x "$candidate" ]; then
      exec "$candidate" git-ssh "$@"
    fi
  done
  tddy_fail "git-ssh: tddy-tools is not installed on this target (no tddy-tools besides this shim on PATH), so git over SSH cannot unlock the session's key"
}

[ $# -ge 1 ] || tddy_usage
tddy_command="$1"
shift
case "$tddy_command" in
  send) tddy_send "$@" ;;
  monitor) tddy_monitor "$@" ;;
  git-ssh) tddy_git_ssh "$@" ;;
  -h | --help | help)
    printf 'usage: tddy-tools send --to <session-id> [--reply-to <message-id>] [--host <daemon-id>] <text>|-\n' >&2
    printf '       tddy-tools monitor [--once]\n' >&2
    exit 0
    ;;
  *)
    tddy_fail "'$tddy_command' is not available on a target"
    ;;
esac
