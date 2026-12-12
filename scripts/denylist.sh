#!/usr/bin/env bash
# Fails when a tracked file mentions something that must not be public:
# private repositories and paths, internal hosts and addresses, server
# environment variables, secrets, prompt files or operator-only endpoints.
#
#   scripts/denylist.sh            exit 1 on any hit not in scripts/denylist.allow
#   scripts/denylist.sh --all      list every hit, allowed or not
#
# scripts/denylist.allow: one `<path>:<ERE>` per line; a hit in <path> whose
# line matches <ERE> is accepted. Keep every entry justified in a comment.
set -euo pipefail
cd "$(dirname "$0")/.."

show_all=0
[[ "${1:-}" == "--all" ]] && show_all=1

patterns=(
  'private-repo|infervisor/inferos|storyvis/svstudio|docs/inferos'
  'private-path|be/svapi|svrouter[-_]core|inferos[-_](common|cli|verify|console)'
  'internal-host|beta-api\.|\.internal\b|svc\.cluster\.local|infervisor\.ai'
  'private-ip|\b10\.[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}\b|\b192\.168\.[0-9]{1,3}\.[0-9]{1,3}\b|\b172\.(1[6-9]|2[0-9]|3[01])\.[0-9]{1,3}\.[0-9]{1,3}\b|\b100\.(6[4-9]|[7-9][0-9]|1[01][0-9]|12[0-7])\.[0-9]{1,3}\.[0-9]{1,3}\b'
  'server-env|\b(INFEROS|SVAPI|SVSTUDIO)_[A-Z0-9_]+|DATABASE_URL|GOOGLE_APPLICATION_CREDENTIALS|CLOUDFLARE_[A-Z_]+|\bR2_[A-Z_]+'
  'secret|BEGIN [A-Z ]*PRIVATE KEY|AKIA[0-9A-Z]{16}|\bsk-[A-Za-z0-9]{20,}|\bghp_[A-Za-z0-9]{20,}|\bxox[abp]-[A-Za-z0-9-]{10,}|AIza[0-9A-Za-z_-]{35}'
  'prompt-file|include_str!\(".*\.txt"\)|prompts/[a-z_]+\.txt'
  'operator-endpoint|/api/v1/(admin|operations|infra|router/admin|tenancy/admin|console)\b'
)

if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  mapfile -t files < <(git ls-files)
else
  mapfile -t files < <(find . -type f -not -path './target/*' -not -path './.git/*' | sed 's#^\./##' | sort)
fi
# This script and its allowlist name the patterns themselves.
files=($(printf '%s\n' "${files[@]}" | grep -vE '^scripts/denylist\.(sh|allow)$' | grep -vE '^(LICENSE-|Cargo\.lock$)'))

allow=()
[[ -f scripts/denylist.allow ]] && mapfile -t allow < <(grep -vE '^\s*(#|$)' scripts/denylist.allow)

hits=0
for entry in "${patterns[@]}"; do
  label=${entry%%|*}
  regex=${entry#*|}
  while IFS= read -r hit; do
    [[ -z "$hit" ]] && continue
    path=${hit%%:*}
    rest=${hit#*:}
    line=${rest#*:}
    allowed=0
    for a in "${allow[@]}"; do
      apath=${a%%:*}
      aregex=${a#*:}
      if [[ "$path" == "$apath" ]] && grep -qE -- "$aregex" <<<"$line"; then allowed=1; break; fi
    done
    if (( allowed == 0 )); then
      echo "DENY [$label] $hit"
      hits=$((hits + 1))
    elif (( show_all )); then
      echo "allow [$label] $hit"
    fi
  done < <(grep -nHE -- "$regex" "${files[@]}" 2>/dev/null || true)
done

if (( hits > 0 )); then
  echo "denylist: $hits hit(s). Remove them, or justify an entry in scripts/denylist.allow." >&2
  exit 1
fi
echo "denylist: clean"
