#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

test -s "$ROOT_DIR/rom/local_manifest.xml"
test -x "$ROOT_DIR/rom/build-lineage.sh"
test -x "$ROOT_DIR/rom/validate-arm-translation.sh"
test -x "$ROOT_DIR/rom/validate-android-prebuilt.sh"
test -x "$ROOT_DIR/rom/stage-lineage-components.sh"
bash -n "$ROOT_DIR/rom/build-lineage.sh"
test -s "$ROOT_DIR/rom/arm_translation.mk"
test -s "$ROOT_DIR/rom/profiles/minimal.mk"
test -s "$ROOT_DIR/rom/profiles/gapps.mk"
test -s "$ROOT_DIR/android/MicAndroidIme/Android.bp"
grep -q 'android_device_pc_x86_64' "$ROOT_DIR/rom/local_manifest.xml"
grep -q 'lineage_pc_x86_64-cp2a-userdebug' "$ROOT_DIR/rom/build-lineage.sh"
grep -q 'libndk_translation.so' "$ROOT_DIR/rom/arm_translation.mk"
grep -q 'libhoudini.so' "$ROOT_DIR/rom/arm_translation.mk"
grep -q 'PRODUCT_PACKAGES += MicAndroidIme' "$ROOT_DIR/rom/profiles/minimal.mk"
grep -q 'MIC_ENABLE_GAPPS' "$ROOT_DIR/rom/build-lineage.sh"
grep -q 'persist.mic.gapps.enabled=0' "$ROOT_DIR/rom/profiles/minimal.mk"
grep -q 'vendor/mic/gapps/gapps.mk' "$ROOT_DIR/rom/profiles/gapps.mk"
grep -q 'vendor/mic/arm_translation' "$ROOT_DIR/rom/build-lineage.sh"
grep -q 'arm_translation.mk' "$ROOT_DIR/rom/build-lineage.sh"
grep -q 'MIC_SKIP_SYNC' "$ROOT_DIR/rom/build-lineage.sh"
grep -q 'MIC_PREBUILT_SYSTEM_IMAGE' "$ROOT_DIR/rom/build-lineage.sh"
grep -q 'MIC_PREBUILT_ANDROID_DIR' "$ROOT_DIR/rom/build-lineage.sh"
grep -q 'MIC_LINEAGE_COMPONENTS_DIR' "$ROOT_DIR/rom/build-lineage.sh"
"$ROOT_DIR/rom/validate-arm-translation.sh"
printf 'ROM configuration: PASS\n'
