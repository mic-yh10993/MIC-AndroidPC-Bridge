#!/usr/bin/env bash
set -euo pipefail

PACKAGE_DIR=${1:?usage: validate-android-prebuilt.sh PACKAGE_DIR}
test -d "$PACKAGE_DIR" || {
  echo "Android prebuilt package directory does not exist: $PACKAGE_DIR" >&2
  exit 2
}

# SDK AVD packages commonly use system.img; accept system-qemu.img as well.
system_image=""
for candidate in "$PACKAGE_DIR/system.img" "$PACKAGE_DIR/system-qemu.img"; do
  if test -s "$candidate"; then
    system_image="$candidate"
    break
  fi
done
test -n "$system_image" || {
  echo "no system.img or system-qemu.img found in $PACKAGE_DIR" >&2
  exit 3
}

# The package is supplied by the user/build host. Do not copy or redistribute
# Google APIs/Play assets from this repository.
printf 'Android prebuilt system image: %s\n' "$system_image"
for optional in vendor.img ramdisk.img kernel-ranchu kernel-ranchu-64; do
  test -e "$PACKAGE_DIR/$optional" && printf 'optional component: %s\n' "$optional"
done
printf 'Android prebuilt contract: PASS\n'
