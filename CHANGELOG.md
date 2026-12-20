# Changelog

## 0.9.0 — Desktop bridge and guest control bindings

- Added optional KVM/QEMU/adb environment checks to `doctor` command.
- Added `mic-androidpc-bridge avd-plan` subcommand for QEMU/KVM launch plan generation.
- Added ADB guest control bindings (`adb_list_packages`, `adb_start_activity`, `adb_install`, `adb_uninstall`) to Rust runtime and Python `Bridge`.
- Added CLI commands: `list-packages`, `start`, `install`, `uninstall` for Android guest control.
- Added Wayland surface lifecycle state machine (`SurfaceState`) with strict transition validation.
- Added `SurfaceManager` multi-surface manager for Wayland window bridge (focus tracking, app_id lookup, close cleanup).
- Routed `Request::Desktop` events through `SurfaceManager.handle_event()` in Rust runtime control plane.
- Added Python `micbridge.desktop_event` module: create_surface, configure_surface, close_surface, clipboard_offer, clipboard_data, drop_files clients over Unix socket JSON-lines protocol.
- Persisted GApps toggle to `~/.config/MIC-AndroidPC-Bridge/settings.json` and synced with runtime on startup.
- Added IME `send_focus_changed()` and `send_cursor_rect()` convenience methods.

## 0.8.0 — Runtime control plane and product profiles

- Added the Rust `mic-androidpc-runtime` Unix socket control plane.
- Added launch, open, stop, status operations and runtime state tests.
- Added a minimal LineageOS product profile instead of taking the full app set.
- Added optional GApps profile and `settings gapps on|off|status` software setting.
- Added Rust formatting, test, release-build and profile validation to CI.

## 0.7.0 — MIC-AndroidPC-Bridge rename and ROM build

- Renamed the repository and product to `MIC-AndroidPC-Bridge`.
- Removed Waydroid from the runtime execution path.
- Added the `mic-androidpc-runtime` command contract.
- Added a reproducible LineageOS x86_64 source manifest and build script.
- Added ARM64 `libndk_translation` and optional ARM32 Houdini native-bridge configuration.
- Added a manual GitHub Actions ROM build workflow and local ROM validation.

## 0.6.0 — Stage 6

- Added the AOSP/LineageOS `MicAndroidIme` Soong module.
- Added a privileged Android `InputMethodService` with abstract LocalSocket transport.
- Added Android handling for `commit_text` and fallback `key_event` messages.
- Added CI structure checks for the ROM module.

## 0.5.0 — Stage 5

- Added `drop` for file-manager custom actions and stdin-based file delivery.
- Added batch opening and dry-run validation without Waydroid.
- Prevented same-name files from overwriting each other in the shared directory.

## 0.4.0 — Stage 4

- Added a versioned JSON-lines IME bridge protocol.
- Added commit-text, key-event, focus, and cursor-rectangle messages.
- Added a Unix socket client for the future Android proxy IME.
- Added protocol validation and socket integration tests.

## 0.3.0 — Stage 3

- Added `doctor` command with JSON diagnostics.
- Added checks for Waydroid, Wayland, writable shared storage, and desktop application storage.
- Added optional live Waydroid container status check.

## 0.2.0 — Stage 2

- Added freedesktop `.desktop` MIME handler generation.
- Added `register` and `unregister` CLI commands.
- Added validation for Android package names and MIME types.
- Added tests for safe Exec values, installation, removal, and invalid input.

## 0.1.0 — Stage 1

- Added a runtime adapter interface with a Waydroid implementation.
- Added shared-file copying and URI generation.
- Added a bridge service for opening host files in Android packages.
- Added CLI commands: `launch` and `open`.
- Added unit tests using a fake runtime.
