from __future__ import annotations

import json
from dataclasses import asdict, dataclass
from pathlib import Path


SETTINGS_DIR = Path("~/.config/MIC-AndroidPC-Bridge").expanduser()
SETTINGS_FILE = SETTINGS_DIR / "settings.json"


@dataclass
class Settings:
    gapps_enabled: bool = False


class SettingsStore:
    def __init__(self, path: Path | None = None) -> None:
        self.path = (path or SETTINGS_FILE).expanduser()

    def load(self) -> Settings:
        if not self.path.exists():
            return Settings()
        try:
            data = json.loads(self.path.read_text(encoding="utf-8"))
            return Settings(gapps_enabled=bool(data.get("gapps_enabled", False)))
        except (OSError, ValueError, TypeError):
            return Settings()

    def save(self, settings: Settings) -> Settings:
        self.path.parent.mkdir(parents=True, exist_ok=True)
        temporary = self.path.with_suffix(".tmp")
        temporary.write_text(
            json.dumps(asdict(settings), ensure_ascii=False, indent=2) + "\n",
            encoding="utf-8",
        )
        temporary.replace(self.path)
        return settings

    def set_gapps(self, enabled: bool) -> Settings:
        settings = self.load()
        settings.gapps_enabled = enabled
        return self.save(settings)

    @staticmethod
    def load_path() -> Path:
        return SETTINGS_FILE

    @staticmethod
    def settings_dir() -> Path:
        return SETTINGS_DIR
