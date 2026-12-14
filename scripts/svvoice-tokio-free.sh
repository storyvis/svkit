#!/usr/bin/env bash
# svvoice runs in the browser, so it must build without a Tokio runtime. It may
# reach tokio only through tokio-util (for `CancellationToken`), and tokio may
# have no feature beyond `sync`. Fails otherwise, for the host and for wasm32.
#
#   scripts/svvoice-tokio-free.sh
set -euo pipefail
cd "$(dirname "$0")/.."

allowed_features='^(default|sync)?$'
status=0
for target in "" "wasm32-unknown-unknown"; do
  label=${target:-host}
  args=(--locked -p svvoice -e normal --prefix none)
  [[ -n "$target" ]] && args+=(--target "$target")

  # `tokio v1.2.3 default,sync`; empty when svvoice doesn't reach tokio at all.
  line=$(cargo tree "${args[@]}" --format '{p} {f}' | awk '$1 == "tokio" { print; exit }')
  if [[ -z "$line" ]]; then
    echo "ok ($label): svvoice does not depend on tokio"
    continue
  fi

  features=$(awk '{ print $3 }' <<<"$line")
  for f in ${features//,/ }; do
    if ! [[ "$f" =~ $allowed_features ]]; then
      echo "FAIL ($label): svvoice enables tokio feature '$f'"
      status=1
    fi
  done

  # tokio's direct dependents within svvoice's tree: only tokio-util.
  while read -r name _; do
    if [[ "$name" != "tokio" && "$name" != "tokio-util" ]]; then
      echo "FAIL ($label): svvoice reaches tokio through '$name'"
      status=1
    fi
  done < <(cargo tree "${args[@]}" -i tokio --depth 1 --format '{p}')

  [[ $status -eq 0 ]] && echo "ok ($label): $line, through tokio-util only"
done

if [[ $status -ne 0 ]]; then
  echo
  cargo tree --locked -p svvoice -e normal,features -i tokio
fi
exit $status
