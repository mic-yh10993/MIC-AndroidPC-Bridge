#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
SRC_DIR=${LINEAGE_SRC_DIR:-"$ROOT_DIR/.lineage-src"}
BRANCH=${LINEAGE_BRANCH:-lineage-24.0}
LUNCH_TARGET=${LINEAGE_LUNCH_TARGET:-lineage_pc_x86_64-cp2a-userdebug}
OUT_DIR=${LINEAGE_OUT_DIR:-"$SRC_DIR/out/target/product/pc_x86_64"}
MIC_ENABLE_GAPPS=${MIC_ENABLE_GAPPS:-0}
MIC_SKIP_SYNC=${MIC_SKIP_SYNC:-0}
MIC_PREBUILT_SYSTEM_IMAGE=${MIC_PREBUILT_SYSTEM_IMAGE:-}
MIC_PREBUILT_ANDROID_DIR=${MIC_PREBUILT_ANDROID_DIR:-}
MIC_LINEAGE_COMPONENTS_DIR=${MIC_LINEAGE_COMPONENTS_DIR:-}

stage_components() {
  if [ -n "$MIC_LINEAGE_COMPONENTS_DIR" ]; then
    "$ROOT_DIR/rom/stage-lineage-components.sh" "$MIC_LINEAGE_COMPONENTS_DIR"
  fi
}

mkdir -p "$ROOT_DIR/artifacts"
if [ -n "$MIC_PREBUILT_SYSTEM_IMAGE" ]; then
  test -s "$MIC_PREBUILT_SYSTEM_IMAGE" || {
    echo "prebuilt system image is missing or empty: $MIC_PREBUILT_SYSTEM_IMAGE" >&2
    exit 4
  }
  cp "$MIC_PREBUILT_SYSTEM_IMAGE" "$ROOT_DIR/artifacts/mic-androidpc-system.img"
  stage_components
  printf 'reused prebuilt %s\n' "$ROOT_DIR/artifacts/mic-androidpc-system.img"
  exit 0
fi
if [ -n "$MIC_PREBUILT_ANDROID_DIR" ]; then
  "$ROOT_DIR/rom/validate-android-prebuilt.sh" "$MIC_PREBUILT_ANDROID_DIR"
  prebuilt_image="$MIC_PREBUILT_ANDROID_DIR/system.img"
  test -s "$prebuilt_image" || prebuilt_image="$MIC_PREBUILT_ANDROID_DIR/system-qemu.img"
  cp "$prebuilt_image" "$ROOT_DIR/artifacts/mic-androidpc-system.img"
  stage_components
  printf 'reused official Android prebuilt %s\n' "$ROOT_DIR/artifacts/mic-androidpc-system.img"
  exit 0
fi

need() { command -v "$1" >/dev/null 2>&1 || { echo "missing required command: $1" >&2; exit 2; }; }
need repo
need git
need python3

mkdir -p "$SRC_DIR"
if [ ! -d "$SRC_DIR/.repo" ]; then
  (
    cd "$SRC_DIR"
    repo init -u https://github.com/LineageOS/android.git -b "$BRANCH" --depth=1 --git-lfs --no-repo-verify
  )
fi
mkdir -p "$SRC_DIR/.repo/local_manifests"
cp "$ROOT_DIR/rom/local_manifest.xml" "$SRC_DIR/.repo/local_manifests/mic-androidpc.xml"
if [ "$MIC_SKIP_SYNC" != "1" ]; then
  (
    cd "$SRC_DIR"
    repo sync -c --no-tags --no-clone-bundle --force-sync -j"${REPO_JOBS:-2}"
  )
else
  test -d "$SRC_DIR/.repo" || {
    echo 'MIC_SKIP_SYNC=1 requires an initialized LineageOS source tree' >&2
    exit 5
  }
  printf 'skipping repo sync; reusing %s\n' "$SRC_DIR"
fi

# The device tree is only the Android/LineageOS base. Window, file, input and
# process integration are supplied by MIC-AndroidPC-Bridge, not by Waydroid.

mkdir -p "$SRC_DIR/device/mic/androidpc"
cp -r "$ROOT_DIR/android/MicAndroidIme" "$SRC_DIR/device/mic/androidpc/"
cp "$ROOT_DIR/rom/profiles/minimal.mk" "$SRC_DIR/device/mic/androidpc/minimal.mk"
cp "$ROOT_DIR/rom/profiles/gapps.mk" "$SRC_DIR/device/mic/androidpc/gapps.mk"
mkdir -p "$SRC_DIR/vendor/mic/arm_translation"
cp "$ROOT_DIR/rom/arm_translation.mk" \
  "$SRC_DIR/vendor/mic/arm_translation/arm_translation.mk"
cat > "$SRC_DIR/device/mic/androidpc/product.mk" <<'EOF'
# MIC-AndroidPC-Bridge product additions.
$(call inherit-product, device/mic/androidpc/minimal.mk)
$(call inherit-product-if-exists, vendor/mic/arm_translation/arm_translation.mk)
EOF
if [ "$MIC_ENABLE_GAPPS" = "1" ]; then
  test -s "$SRC_DIR/vendor/mic/gapps/gapps.mk" || {
    echo "MIC_ENABLE_GAPPS=1 requires vendor/mic/gapps/gapps.mk from the builder" >&2
    exit 3
  }
  printf '%s\n' '$(call inherit-product, device/mic/androidpc/gapps.mk)' >> "$SRC_DIR/device/mic/androidpc/product.mk"
fi

source "$SRC_DIR/build/envsetup.sh"
lunch "$LUNCH_TARGET"
m -j"${JOBS:-$(nproc)}" systemimage

cp "$OUT_DIR/system.img" "$ROOT_DIR/artifacts/mic-androidpc-system.img"
printf 'built %s\n' "$ROOT_DIR/artifacts/mic-androidpc-system.img"
