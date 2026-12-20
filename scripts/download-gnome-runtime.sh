#!/usr/bin/env bash
# Shared by the PDF and diagram packagers. A build cache is optional and
# contains only archives checked against the pins in the calling scripts.
set -euo pipefail
if [[ $# -ne 3 || ! $2 =~ ^[0-9a-f]{64}$ ]]; then
  printf 'Usage: %s URL SHA256 OUTPUT\n' "$0" >&2
  exit 2
fi
url=$1
digest=$2
output=$3
cache=${STUDIO_GNOME_RUNTIME_CACHE:-}
check_archive() {
  local actual
  actual=$(sha256sum < "$1") || return 1
  [[ ${actual%% *} == "$digest" ]]
}
if [[ -n $cache && -f "$cache/$digest" ]]; then
  cp -- "$cache/$digest" "$output"
  if check_archive "$output"; then
    printf 'Reused verified %s\n' "${url##*/}"
    exit 0
  fi
  printf 'Ignoring damaged cached %s\n' "${url##*/}" >&2
fi
curl --fail --location --silent --show-error --connect-timeout 15 \
  --max-time 120 --retry 2 --retry-all-errors --retry-max-time 150 "$url" --output "$output"
if ! check_archive "$output"; then
  printf 'Unexpected SHA-256 for %s\n' "${url##*/}" >&2
  exit 1
fi
if [[ -n $cache ]]; then
  mkdir -p -- "$cache"
  temporary=$(mktemp "$cache/.runtime.XXXXXX")
  trap 'rm -f -- "$temporary"' EXIT
  cp -- "$output" "$temporary"
  mv -T -- "$temporary" "$cache/$digest"
fi
