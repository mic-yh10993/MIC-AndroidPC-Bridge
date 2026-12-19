from __future__ import annotations

import argparse
import os
import subprocess
import sys
from pathlib import Path

from .core import Bridge, MicAndroidRuntime, SharedFiles
from .desktop import DesktopApp, DesktopRegistry
from .doctor import collect, runtime_status
from .settings import SettingsStore


class _NoopRuntime:
    def launch(self, package: str, uri: str | None = None) -> None:
        return None


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog="mic-androidpc-bridge")
    parser.add_argument(
        "--shared-dir",
        type=Path,
        default=Path(os.environ.get("ARCBRIDGE_SHARED_DIR", "~/.local/share/MIC-AndroidPC-Bridge/Host")),
        help="directory visible to Android (default: ~/.local/share/MIC-AndroidPC-Bridge/Host)",
    )
    sub = parser.add_subparsers(dest="command", required=True)

    launch = sub.add_parser("launch", help="launch an Android package")
    launch.add_argument("package")

    open_file = sub.add_parser("open", help="copy a host file and ask an Android app to open it")
    open_file.add_argument("package")
    open_file.add_argument("file", type=Path)

    drop = sub.add_parser("drop", help="receive dropped files and open them in an Android package")
    drop.add_argument("package")
    drop.add_argument("files", nargs="*", type=Path)
    drop.add_argument("--stdin", action="store_true", help="read one file path per line from stdin")
    drop.add_argument("--dry-run", action="store_true", help="copy and print URIs without launching Android")

    register = sub.add_parser("register", help="register an Android package for MIME types")
    _add_desktop_options(register)

    unregister = sub.add_parser("unregister", help="remove a previously registered MIME handler")
    unregister.add_argument("package")
    unregister.add_argument("--desktop-id")
    unregister.add_argument("--desktop-dir", type=Path)

    doctor = sub.add_parser("doctor", help="check the host integration environment")
    doctor.add_argument("--status", action="store_true", help="also query the self-owned runtime")

    settings = sub.add_parser("settings", help="manage MIC-AndroidPC-Bridge software settings")
    settings_sub = settings.add_subparsers(dest="settings_command", required=True)
    gapps = settings_sub.add_parser("gapps", help="control optional Google Apps integration")
    gapps.add_argument("action", choices=("on", "off", "status"))
    gapps.add_argument("--file", type=Path, help="override settings file for testing")
    return parser


def _add_desktop_options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("package")
    parser.add_argument("--mime", action="append", required=True, dest="mime_types")
    parser.add_argument("--name")
    parser.add_argument("--desktop-id")
    parser.add_argument("--desktop-dir", type=Path)


def _desktop_app(args: argparse.Namespace) -> DesktopApp:
    return DesktopApp(
        package=args.package,
        mime_types=tuple(args.mime_types),
        name=args.name,
        desktop_id=args.desktop_id,
        shared_dir=args.shared_dir,
    )


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    if args.command == "doctor":
        report = collect(args.shared_dir)
        checks = list(report.checks)
        if args.status:
            checks.append(runtime_status())
            report = type(report)(tuple(checks))
        print(report.to_json())
        return 0 if report.ok else 1
    if args.command == "settings":
        store = SettingsStore(args.file)
        if args.settings_command == "gapps":
            if args.action == "on":
                settings = store.set_gapps(True)
            elif args.action == "off":
                settings = store.set_gapps(False)
            else:
                settings = store.load()
            try:
                MicAndroidRuntime().configure_gapps(settings.gapps_enabled)
            except (OSError, subprocess.CalledProcessError):
                # The setting remains valid even when the runtime is not running.
                # A later runtime startup reads the persisted host setting.
                pass
            print("on" if settings.gapps_enabled else "off")
            return 0
    if args.command == "register":
        registry = DesktopRegistry(args.desktop_dir)
        path = registry.install(_desktop_app(args))
        registry.refresh()
        print(path)
        return 0
    if args.command == "unregister":
        app = DesktopApp(args.package, ("application/octet-stream",), desktop_id=args.desktop_id)
        registry = DesktopRegistry(args.desktop_dir)
        removed = registry.uninstall(app)
        registry.refresh()
        print("removed" if removed else "not found")
        return 0

    bridge = Bridge(MicAndroidRuntime(), SharedFiles(args.shared_dir))
    if args.command == "launch":
        bridge.launch(args.package)
        return 0
    if args.command == "drop":
        files = list(args.files)
        if args.stdin:
            files.extend(Path(line.strip()) for line in sys.stdin if line.strip())
        if not files:
            raise SystemExit("drop requires files or --stdin")
        if args.dry_run:
            bridge = Bridge(_NoopRuntime(), SharedFiles(args.shared_dir))
        for result in bridge.open_files(args.package, files):
            print(result.uri)
        return 0
    result = bridge.open_file(args.package, args.file)
    print(result.uri)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
