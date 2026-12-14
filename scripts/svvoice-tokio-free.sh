#!/usr/bin/env bash
# svvoice runs in the browser, so it must build without a Tokio runtime. It may
# reach tokio only through tokio-util (for `CancellationToken`), and tokio may
# have no feature beyond `sync`. Fails otherwise, for the host and for wasm32.
# tokio-util always brings tokio, so a tree without tokio fails too: the check
# never passes without having looked at it.
#
#   scripts/svvoice-tokio-free.sh
set -euo pipefail
cd "$(dirname "$0")/.."
# CI sets CARGO_TERM_COLOR=always; colour codes would break the matching.
export CARGO_TERM_COLOR=never

allowed_feature='^(default|sync)$'
status=0
for target in "" "wasm32-unknown-unknown"; do
  label=${target:-host}
  args=(--locked -p svvoice -e normal --prefix none --color never)
  [[ -n "$target" ]] && args+=(--target "$target")
  bad=0

  # One `tokio v1.2.3|default,sync` line per tokio version (repeats end in ` (*)`).
  tree=$(cargo tree "${args[@]}" --format '{p}|{f}')
  tokios=$(awk -F'|' '$1 ~ /^tokio v/' <<<"$tree" | sed 's/ (\*)$//' | sort -u)
  if [[ -z "$tokios" ]]; then
    echo "FAIL ($label): no tokio in svvoice's tree, but tokio-util always brings it"
    status=1
    continue
  fi

  while IFS='|' read -r package features; do
    IFS=',' read -r -a feature_list <<<"$features"
    for f in "${feature_list[@]}"; do
      if ! [[ "$f" =~ $allowed_feature ]]; then
        echo "FAIL ($label): $package has feature '$f'"
        bad=1
      fi
    done

    # This tokio's direct dependents within svvoice's tree: only tokio-util.
    dependents=$(cargo tree "${args[@]}" -i "tokio@${package#tokio v}" --depth 1 --format '{p}')
    while read -r name _; do
      if [[ "$name" != "tokio" && "$name" != "tokio-util" ]]; then
        echo "FAIL ($label): $package is reached through '$name'"
        bad=1
      fi
    done <<<"$dependents"

    if [[ $bad -eq 0 ]]; then
      echo "ok ($label): $package ($features), through tokio-util only"
    fi
  done <<<"$tokios"
  if [[ $bad -ne 0 ]]; then status=1; fi
done

if [[ $status -ne 0 ]]; then
  echo
  cargo tree --locked -p svvoice -e normal,features -i tokio --color never || true
fi
exit $status
