#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
SOURCE_DIR=${1:?usage: stage-lineage-components.sh COMPONENT_DIR}
OUTPUT_DIR=${2:-"$ROOT_DIR/artifacts/lineage-components"}

 test -d "$SOURCE_DIR" || {
  echo "Lineage component directory does not exist: $SOURCE_DIR" >&2
  exit 2
}

rm -rf "$OUTPUT_DIR"
mkdir -p "$OUTPUT_DIR/arm_translation/lib64" "$OUTPUT_DIR/arm_translation/lib" "$OUTPUT_DIR/gapps"

if test -s "$SOURCE_DIR/gapps/gapps.mk"; then
  cp "$SOURCE_DIR/gapps/gapps.mk" "$OUTPUT_DIR/gapps/gapps.mk"
  printf 'GApps profile staged\n'
else
  printf 'GApps profile not supplied\n'
fi

for candidate in libndk_translation.so libhoudini.so; do
  if test -s "$SOURCE_DIR/arm_translation/lib64/$candidate"; then
    file "$SOURCE_DIR/arm_translation/lib64/$candidate" | grep -Eq 'ELF .*shared object'
    cp "$SOURCE_DIR/arm_translation/lib64/$candidate" "$OUTPUT_DIR/arm_translation/lib64/$candidate"
  fi
  if test -s "$SOURCE_DIR/arm_translation/lib/$candidate"; then
    file "$SOURCE_DIR/arm_translation/lib/$candidate" | grep -Eq 'ELF .*shared object'
    cp "$SOURCE_DIR/arm_translation/lib/$candidate" "$OUTPUT_DIR/arm_translation/lib/$candidate"
  fi
done

if test -s "$OUTPUT_DIR/arm_translation/lib/libhoudini.so"; then
  test "${MIC_ALLOW_AUTHORIZED_HOUDINI:-0}" = 1 || {
    echo 'libhoudini.so requires MIC_ALLOW_AUTHORIZED_HOUDINI=1 on an authorized builder' >&2
    exit 3
  }
fi

cat > "$OUTPUT_DIR/manifest.json" <<EOF
{
  "source": "external-lineage-components",
  "gapps_profile": $(test -s "$OUTPUT_DIR/gapps/gapps.mk" && echo true || echo false),
  "arm64_translation": $(test -s "$OUTPUT_DIR/arm_translation/lib64/libndk_translation.so" && echo true || echo false),
  "arm32_houdini": $(test -s "$OUTPUT_DIR/arm_translation/lib/libhoudini.so" && echo true || echo false),
  "note": "Components are external inputs; this repository does not redistribute Google or Houdini binaries."
}
EOF
printf 'Lineage component staging: PASS\n'
