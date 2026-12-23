#!/usr/bin/env bash
# Re-record tddy-git-stub's golden outputs from REAL git. A person runs this when the contract grows;
# no test runs it, so no test runs real git. Usage: packages/tddy-git-stub/record-goldens.sh [scenario…]
# Keep the scenario rules in step with tests/support/mod.rs: lines are `# comment`,
# `> <file> <text…>` (write the file, creating directories), `>> <file> <text…>` (append a line), `! <op> …` (a file operation: `rm`,
# `mkdir`, `touch`, `chmod` (+x), `ln <target> <link>`, `mv <from> <to>`, `date <unix>` — the author
# and committer date of the commands that follow), or git arguments split on spaces, where `@SP@`
# stands for a space inside one argument. Paths are written as $ROOT / $PARENT; author, committer
# and dates are fixed. Only stdout and the exit status are recorded.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# Goldens record REAL git, never the stub: the dev shell puts the fixture `git` shim first on
# PATH, so strip it (and any TDDY_GIT_BIN the shell exported) before recording. Recording stub
# output as a golden would make conformance compare the stub against itself.
PATH="$(echo "$PATH" | tr ':' '\n' | grep -v 'tests/fixtures/bin' | tr '\n' ':' | sed 's/:$//')"
unset TDDY_GIT_BIN
command -v git | grep -q 'tests/fixtures/bin' && { echo "record-goldens.sh: git still resolves to the fixture shim" >&2; exit 1; }
scenarios=("$@")
[[ ${#scenarios[@]} -gt 0 ]] || scenarios=("$here"/tests/scenarios/*.txt)
export GIT_AUTHOR_NAME=tddy GIT_AUTHOR_EMAIL=tddy@example.com GIT_AUTHOR_DATE="1700000000 +0000"
export GIT_COMMITTER_NAME=tddy GIT_COMMITTER_EMAIL=tddy@example.com GIT_COMMITTER_DATE="1700000000 +0000"
export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
for scenario in "${scenarios[@]}"; do
  export GIT_AUTHOR_DATE="1700000000 +0000" GIT_COMMITTER_DATE="1700000000 +0000"
  name="$(basename "$scenario" .txt)"
  parent="$(cd "$(mktemp -d)" && pwd -P)"
  root="$parent/repo"; mkdir "$root"
  out="$here/tests/golden/$name.out"; : > "$out"
  while IFS= read -r line; do
    [[ -z "$line" || "$line" == \#* ]] && continue
    if [[ "$line" == ">> "* ]]; then
      rest="${line#>> }"; file="${rest%% *}"; file="${file//@SP@/ }"; text="${rest#* }"
      mkdir -p "$(dirname "$root/$file")"
      printf '%s\n' "$text" >> "$root/$file"; continue
    fi
    if [[ "$line" == ">"* ]]; then
      rest="${line#> }"; file="${rest%% *}"; file="${file//@SP@/ }"; text="${rest#* }"
      mkdir -p "$(dirname "$root/$file")"
      printf '%s\n' "$text" > "$root/$file"; continue
    fi
    if [[ "$line" == "! "* ]]; then
      read -r -a op <<< "${line#! }"
      case "${op[0]}" in
        rm) rm -rf "$root/${op[1]}" ;;
        mkdir) mkdir -p "$root/${op[1]}" ;;
        touch) mkdir -p "$(dirname "$root/${op[1]}")"; : > "$root/${op[1]}" ;;
        chmod) chmod +x "$root/${op[1]}" ;;
        ln) ln -s "${op[1]}" "$root/${op[2]}" ;;
        mv) mv "$root/${op[1]}" "$root/${op[2]}" ;;
        date) export GIT_AUTHOR_DATE="${op[1]} +0000" GIT_COMMITTER_DATE="${op[1]} +0000" ;;
        *) echo "unknown scenario operation: $line" >&2; exit 1 ;;
      esac
      continue
    fi
    read -r -a argv <<< "$line"
    argv=("${argv[@]//@SP@/ }")
    printf '$ git %s\n' "$line" >> "$out"
    set +e; stdout="$(cd "$root" && HOME="$parent" git "${argv[@]}")"; code=$?; set -e
    stdout="${stdout//$root/\$ROOT}"; stdout="${stdout//$parent/\$PARENT}"
    [[ -n "$stdout" ]] && printf '%s\n' "$stdout" >> "$out"
    printf '[exit %d]\n' "$code" >> "$out"
  done < "$scenario"
  rm -rf "$parent"
  echo "recorded $out"
done
