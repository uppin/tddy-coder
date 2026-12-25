#!/bin/sh
# Repo-bound approval policy for Muse sessions (PreToolUse hook).
#
# Reads the tool call JSON on stdin (hook_event_name, tool_name, tool_input
# with .command/.workdir, permission_mode) and enforces three tiers:
#   deny  (exit 2 + reason on stderr) -> the call is blocked, no prompt.
#   allow (approve envelope on stdout) -> the call proceeds without prompting.
#   anything else (exit 0, silent)    -> normal approval flow (may prompt).
#
# The approve envelope ({"decision":"approve"}) is Claude-hook-compatible.
# Verified on this host: the hook fires per Bash call, stdin carries
# tool_input.command, exit 2 blocks with the message, exit 0 proceeds.
# Whether the envelope skips an interactive prompt (vs plain exit 0) is
# assumed from the shared hook protocol, not observed headlessly.
# Requires python3 on PATH (daemon hosts and dev shells have it).
set -u

input=$(cat)
command=$(printf '%s' "$input" | python3 -c "import json,sys; print(json.load(sys.stdin).get('tool_input',{}).get('command',''))" 2>/dev/null) || exit 0
workdir=$(printf '%s' "$input" | python3 -c "import json,sys; d=json.load(sys.stdin); print(d.get('tool_input',{}).get('workdir',d.get('cwd','')))" 2>/dev/null) || exit 0
[ -n "$command" ] || exit 0

deny() {
    printf 'blocked by repo policy: %s\n' "$1" >&2
    exit 2
}

case "$command" in
    *--no-verify*) deny "--no-verify is never allowed (git commit/push)" ;;
esac

# Bare force push. --force-with-lease is the only permitted form.
if printf '%s' "$command" | grep -Eq '(^|[[:space:];|&])git[[:space:]]+push\b'; then
    pushseg=$(printf '%s' "$command" | sed -n 's/.*git[[:space:]][[:space:]]*push[[:space:]]//p' | sed 's/[;|&].*//')
    if printf '%s' "$pushseg" | grep -Eq -- '--force-with-lease'; then
        :
    elif printf '%s' "$pushseg" | grep -Eq '(^|[[:space:]])-f([[:space:]]|$)|--force([[:space:]]|$)'; then
        deny "plain force push is never allowed (use --force-with-lease)"
    fi
fi

case "$command" in
    *stack\ unstack*) deny "gh stack unstack is never allowed" ;;
esac

# rm -rf outside the session worktree, plus catastrophic roots anywhere.
if printf '%s' "$command" | grep -Eq '(^|[[:space:];|&])rm[[:space:]]+-[a-z]*r'; then
    for root in '/' "$HOME" /home /etc /usr /var; do
        case "$command" in
            *"rm "*"$root "*|*"rm "*"$root/"*|*"rm "*"$root") deny "rm -rf at or above $root" ;;
        esac
    done
    if [ -n "$workdir" ] && [ -d "$workdir" ]; then
        WD="$workdir" CMD="$command" python3 -c "
import os, shlex, sys
wd = os.path.realpath(os.environ['WD'])
try:
    toks = shlex.split(os.environ['CMD'], posix=True)
except ValueError:
    sys.exit(1)
toks = [t for t in toks if t != 'rm']
seen_dashdash = False
for t in toks:
    if t == '--':
        seen_dashdash = True
        continue
    if t.startswith('-') and not seen_dashdash:
        continue
    p = t if os.path.isabs(t) else os.path.join(wd, t)
    if os.path.exists(p):
        p = os.path.realpath(p)
    else:
        p = os.path.normpath(p)
    if p != wd and not p.startswith(wd + os.sep):
        print(p, file=sys.stderr)
        sys.exit(2)
" 2>/dev/null
        [ $? -eq 2 ] && deny "rm -rf outside the session worktree"
    fi
fi

# Downloads (stdout fetches such as health checks still prompt normally).
case "$command" in
    *curl*[[:space:]]-O*|*curl*[[:space:]]-o[[:space:]]*|*curl*[[:space:]]-o-*) deny "curl downloads are never allowed" ;;
    *wget[[:space:]]*) deny "wget is never allowed" ;;
esac

# Secret files: any reader pointed at a .env file.
if printf '%s' "$command" | grep -Eq '(^|[[:space:];|&])(cat|grep|sed|head|tail|less|more|awk)[[:space:]]'; then
    if printf '%s' "$command" | grep -Eq '(^|[[:space:]/'\''"])\.env(\.[^[:space:]/'\''"]*)?([[:space:]]|$|['\''"])'; then
        deny "reading .env files is never allowed"
    fi
fi

# Allow-list: read-only git, gh reads, Bazel test/build/query, repo scripts,
# tddy-tools, ./dev bun, status commands. Everything else falls through to
# the normal approval flow (exit 0, silent).
allow_pattern='^(git (status|log|show|diff|rev-parse|branch|ls-remote|fetch|grep|config --get|remote get-url|merge-base --is-ancestor|worktree list|ls-tree|show-ref|for-each-ref|stash list)( |$)|gh (pr (view|list|status|checks|diff)|run (list|view))( |$)|bazel (test|build|query)( |$)|bazelisk (test|build|query)( |$)|(scripts/ci-status\.sh|scripts/bazel-acceptance\.sh)( |$)|tddy-tools( |$)|(\./)?dev bun( |$)|(ls|df|du|ps|pwd|echo|date|whoami|uname)( |$)|command -v )'
if printf '%s' "$command" | grep -Eq "$allow_pattern"; then
    printf '{"decision":"approve","reason":"repo policy allowlist"}\n'
    exit 0
fi

exit 0
