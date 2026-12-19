#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
RUNTIME="$ROOT_DIR/runtime/target/release/mic-androidpc-runtime"
TMP_DIR=$(mktemp -d)
SOCKET="$TMP_DIR/runtime.sock"
trap 'if test -n "${SERVER_PID:-}"; then kill "$SERVER_PID" 2>/dev/null || true; fi; rm -rf "$TMP_DIR"' EXIT

touch "$TMP_DIR/system.img"
mkdir -p "$TMP_DIR/components"
printf '%s\n' '{"gapps_profile":false,"arm64_translation":false,"arm32_houdini":false}' > "$TMP_DIR/components/manifest.json"
plan=$($RUNTIME guest-plan \
  --backend test \
  --executable /bin/true \
  --system-image "$TMP_DIR/system.img" \
  --data-dir "$TMP_DIR/data" \
  --shared-dir "$TMP_DIR/shared" \
  --components-dir "$TMP_DIR/components" \
  --memory-mb 2048 \
  --cpus 2)
printf '%s\n' "$plan" | grep -q '"executable": "/bin/true"'
printf '%s\n' "$plan" | grep -q -- '--components-dir'
test -d "$TMP_DIR/data"
test -d "$TMP_DIR/shared"

mkdir -p "$TMP_DIR/avd" "$TMP_DIR/avd-data" "$TMP_DIR/avd-shared"
touch "$TMP_DIR/avd/system.img" "$TMP_DIR/avd/vendor.img" \
  "$TMP_DIR/avd/ramdisk.img" "$TMP_DIR/avd/kernel-ranchu-64"
avd_plan=$($RUNTIME avd-plan \
  --package-dir "$TMP_DIR/avd" \
  --qemu /fake/qemu-system-x86_64 \
  --data-dir "$TMP_DIR/avd-data" \
  --shared-dir "$TMP_DIR/avd-shared" \
  --memory-mb 2048 \
  --cpus 2)
printf '%s\n' "$avd_plan" | grep -q 'q35,accel=kvm'
printf '%s\n' "$avd_plan" | grep -q 'system.img'
printf '%s\n' "$avd_plan" | grep -q 'mount_tag=micshared'
printf '%s\n' "$avd_plan" | grep -q 'hostfwd=tcp::5555-:5555'
$RUNTIME avd-start \
  --package-dir "$TMP_DIR/avd" \
  --qemu /fake/qemu-system-x86_64 \
  --data-dir "$TMP_DIR/avd-data" \
  --shared-dir "$TMP_DIR/avd-shared" \
  --memory-mb 2048 \
  --cpus 2 \
  --dry-run >/dev/null
rm "$TMP_DIR/avd/system.img"
if $RUNTIME avd-plan \
  --package-dir "$TMP_DIR/avd" \
  --qemu /fake/qemu-system-x86_64 \
  --data-dir "$TMP_DIR/avd-data" \
  --shared-dir "$TMP_DIR/avd-shared" \
  --memory-mb 2048 \
  --cpus 2 >/dev/null 2>&1; then
  echo 'avd-plan unexpectedly accepted a package without system image' >&2
  exit 1
fi

$RUNTIME --socket "$SOCKET" serve >/dev/null 2>&1 &
SERVER_PID=$!
for _ in $(seq 1 50); do
  test -S "$SOCKET" && break
  sleep 0.1
done
test -S "$SOCKET"

$RUNTIME --socket "$SOCKET" configure --gapps on | grep -q 'gapps enabled'
$RUNTIME --socket "$SOCKET" status | grep -q '"gapps_enabled":true'

SOCKET="$SOCKET" python3 - <<'PY'
import json
import os
import socket

path = os.environ["SOCKET"]
requests = [
    {
        "op": "desktop",
        "event": {
            "kind": "create_surface",
            "id": 1,
            "app_id": "com.example.editor",
            "title": "Editor",
            "width": 800,
            "height": 600,
        },
    },
    {
        "op": "desktop",
        "event": {"kind": "drop_files", "uris": ["file:///tmp/example.txt"]},
    },
]
for request in requests:
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as client:
        client.connect(path)
        client.sendall((json.dumps(request) + "\n").encode())
        response = json.loads(client.makefile().readline())
        assert response["kind"] == "ok", response
PY

printf 'runtime smoke: PASS\n'
