from __future__ import annotations

import platform
import shutil
import subprocess
import sys
from pathlib import Path


REPO_ROOT = Path(__file__).resolve().parents[2]
SOURCE = Path(__file__).resolve().parent / "ltk_font_scaler.py"
BIN_DIR = REPO_ROOT / "src-tauri" / "binaries"
DIST_DIR = REPO_ROOT / "tools" / "font-scaler" / "dist"


def target_triple() -> str:
    machine = platform.machine().lower()
    system = platform.system().lower()

    if system == "darwin":
        arch = "aarch64" if machine in {"arm64", "aarch64"} else "x86_64"
        return f"{arch}-apple-darwin"
    if system == "windows":
        arch = "aarch64" if machine in {"arm64", "aarch64"} else "x86_64"
        return f"{arch}-pc-windows-msvc"
    if system == "linux":
        arch = "aarch64" if machine in {"arm64", "aarch64"} else "x86_64"
        return f"{arch}-unknown-linux-gnu"

    raise SystemExit(f"unsupported sidecar build platform: {system}/{machine}")


def main() -> int:
    triple = target_triple()
    BIN_DIR.mkdir(parents=True, exist_ok=True)
    DIST_DIR.mkdir(parents=True, exist_ok=True)

    source_name = "ltk-font-scaler.exe" if platform.system().lower() == "windows" else "ltk-font-scaler"
    existing_dist = DIST_DIR / source_name

    # If the binary is already prebuilt in dist and --rebuild is not requested, copy it directly.
    if existing_dist.exists() and "--rebuild" not in sys.argv:
        dest_name = f"ltk-font-scaler-{triple}.exe" if source_name.endswith(".exe") else f"ltk-font-scaler-{triple}"
        shutil.copy2(existing_dist, BIN_DIR / dest_name)
        print(BIN_DIR / dest_name)
        return 0

    if "--no-bootstrap" not in sys.argv:
        try:
            import PyInstaller.__main__  # noqa: F401
        except ImportError:
            uv = shutil.which("uv")
            if uv is None:
                raise SystemExit(
                    "PyInstaller is required to build the font scaler sidecar. "
                    "Install PyInstaller and fontTools, or install uv so this script can "
                    "run in an isolated dependency environment."
                )
            return subprocess.run(
                [
                    uv,
                    "run",
                    "--with",
                    "pyinstaller",
                    "--with",
                    "fonttools",
                    "python",
                    str(Path(__file__).resolve()),
                    "--no-bootstrap",
                ],
                check=False,
            ).returncode

    subprocess.run(
        [
            sys.executable,
            "-m",
            "PyInstaller",
            "--onefile",
            "--clean",
            "--name",
            "ltk-font-scaler",
            "--distpath",
            str(DIST_DIR),
            "--workpath",
            str(REPO_ROOT / "target" / "font-scaler-pyinstaller"),
            "--specpath",
            str(REPO_ROOT / "target" / "font-scaler-pyinstaller"),
            str(SOURCE),
        ],
        check=True,
    )

    dest_name = f"ltk-font-scaler-{triple}.exe" if source_name.endswith(".exe") else f"ltk-font-scaler-{triple}"
    shutil.copy2(DIST_DIR / source_name, BIN_DIR / dest_name)
    print(BIN_DIR / dest_name)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
