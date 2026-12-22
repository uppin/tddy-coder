#!/usr/bin/env bash
# Re-record tddy-git-stub's golden outputs from REAL git. A person runs this when the contract grows;
# no test runs it, so no test runs real git. Usage: packages/tddy-git-stub/record-goldens.sh [scenario…]
# Keep the scenario rules in step with tests/support/scenario.rs: lines are `# comment`,
# `> <file> <text…>` (write the file), or git arguments split on spaces. Paths are written as $ROOT /
# $PARENT; author, committer and dates are fixed.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
scenarios=("$@")
[[ ${#scenarios[@]} -gt 0 ]] || scenarios=("$here"/tests/scenarios/*.txt)
export GIT_AUTHOR_NAME=tddy GIT_AUTHOR_EMAIL=tddy@example.com GIT_AUTHOR_DATE="1700000000 +0000"
export GIT_COMMITTER_NAME=tddy GIT_COMMITTER_EMAIL=tddy@example.com GIT_COMMITTER_DATE="1700000000 +0000"
export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
for scenario in "${scenarios[@]}"; do
  name="$(basename "$scenario" .txt)"
  parent="$(cd "$(mktemp -d)" && pwd -P)"
  root="$parent/repo"; mkdir "$root"
  out="$here/tests/golden/$name.out"; : > "$out"
  while IFS= read -r line; do
    [[ -z "$line" || "$line" == \#* ]] && continue
    if [[ "$line" == ">"* ]]; then
      rest="${line#> }"; file="${rest%% *}"; text="${rest#* }"
      printf '%s\n' "$text" > "$root/$file"; continue
    fi
    read -r -a argv <<< "$line"
    printf '$ git %s\n' "$line" >> "$out"
    set +e; stdout="$(cd "$root" && HOME="$parent" git "${argv[@]}")"; code=$?; set -e
    stdout="${stdout//$root/\$ROOT}"; stdout="${stdout//$parent/\$PARENT}"
    [[ -n "$stdout" ]] && printf '%s\n' "$stdout" >> "$out"
    printf '[exit %d]\n' "$code" >> "$out"
  done < "$scenario"
  rm -rf "$parent"
  echo "recorded $out"
done
