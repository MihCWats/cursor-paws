"""Copies clean desktop overlay frontend files into dist/ for Tauri bundling (Windows & macOS)."""
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / "dist"


def main():
    if DIST.exists():
        shutil.rmtree(DIST)
    DIST.mkdir(parents=True, exist_ok=True)

    shutil.copy2(ROOT / "overlay.html", DIST / "overlay.html")
    (DIST / "src").mkdir(parents=True, exist_ok=True)
    shutil.copy2(ROOT / "src" / "overlay.js", DIST / "src" / "overlay.js")
    shutil.copytree(ROOT / "src" / "engine", DIST / "src" / "engine")
    shutil.copytree(ROOT / "src" / "audio", DIST / "src" / "audio")
    print(f"Prepared {DIST}")


if __name__ == "__main__":
    main()
