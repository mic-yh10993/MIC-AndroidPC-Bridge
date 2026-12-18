from __future__ import annotations

import argparse
import os
from pathlib import Path

from .core import Bridge, SharedFiles, WaydroidRuntime


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog="arcbridge")
    parser.add_argument(
        "--shared-dir",
        type=Path,
        default=Path(os.environ.get("ARCBRIDGE_SHARED_DIR", "~/.local/share/arc-bridge/Host")),
        help="directory visible to Android (default: ~/.local/share/arc-bridge/Host)",
    )
    sub = parser.add_subparsers(dest="command", required=True)

    launch = sub.add_parser("launch", help="launch an Android package")
    launch.add_argument("package")

    open_file = sub.add_parser("open", help="copy a host file and ask an Android app to open it")
    open_file.add_argument("package")
    open_file.add_argument("file", type=Path)
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    bridge = Bridge(WaydroidRuntime(), SharedFiles(args.shared_dir))
    if args.command == "launch":
        bridge.launch(args.package)
        return 0
    result = bridge.open_file(args.package, args.file)
    print(result.uri)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
