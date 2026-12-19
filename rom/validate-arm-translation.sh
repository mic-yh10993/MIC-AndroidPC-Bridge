#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
TRANSLATION_DIR=${1:-"$ROOT_DIR/vendor/mic/arm_translation"}

check_shared_object() {
  local path=$1
  test -s "$path"
  file "$path" | grep -Eq 'ELF .*shared object'
}

# ARM64 translation is optional for a source-only checkout, but if supplied it
# must be a real shared object. The repository never downloads this artifact.
arm64="$TRANSLATION_DIR/lib64/libndk_translation.so"
if test -e "$arm64"; then
  check_shared_object "$arm64"
  printf 'ARM64 native bridge: supplied and valid (%s)\n' "$arm64"
else
  printf 'ARM64 native bridge: not supplied (build remains source-only)\n'
fi

# Houdini is proprietary and must only be supplied by an authorized builder.
arm32="$TRANSLATION_DIR/lib/libhoudini.so"
if test -e "$arm32"; then
  check_shared_object "$arm32"
  printf 'ARM32 Houdini: supplied by builder; redistribution is not performed\n'
else
  printf 'ARM32 Houdini: not supplied (optional)\n'
fi

# Prevent accidental artifact fetching from entering this validation path.
if grep -nE 'wget|curl|https?://' "$ROOT_DIR/rom/arm_translation.mk"; then
  echo 'ARM translation configuration must not download proprietary artifacts' >&2
  exit 1
fi
printf 'ARM translation contract: PASS\n'
