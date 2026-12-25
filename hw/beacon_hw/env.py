"""KiCad environment for SKiDL. Import this module before `skidl`.

SKiDL looks for the KiCad libraries through `KICAD<n>_SYMBOL_DIR` and
`KICAD<n>_FOOTPRINT_DIR`, and logs a warning at import for every KiCad version
it knows whose variable is unset. Only KiCad 10 is used here (spec 4), so all
of them point at the KiCad 10 install to keep the output readable.
"""

import os
import re
import shutil
import subprocess
from pathlib import Path

KICAD_MIN = (10, 0, 8)  # CI's container runs exactly this one (ADR 0145)
BLENDER_MIN = (5, 3, 0)  # README renders only (ADR 0133); like KiCad, installed outside Nix
HW_DIR = Path(__file__).resolve().parent.parent
LIB_DIR = HW_DIR / "lib"
OUT_DIR = HW_DIR / "out"

_MAC_SHARED = Path("/Applications/KiCad/KiCad.app/Contents/SharedSupport")
_LINUX_SHARED = Path("/usr/share/kicad")


def kicad_shared_dir() -> Path:
    """The KiCad install's shared-support directory (symbols, footprints)."""
    override = os.environ.get("BEACON_KICAD_SHARED")
    if override:
        return Path(override)
    for candidate in (_MAC_SHARED, _LINUX_SHARED):
        if (candidate / "symbols").is_dir():
            return candidate
    raise RuntimeError("KiCad libraries not found; set BEACON_KICAD_SHARED (spec 4)")


def kicad_cli_version() -> tuple[int, ...]:
    """`(10, 0, 8)` from `kicad-cli version`, or an empty tuple when kicad-cli is missing."""
    exe = shutil.which("kicad-cli")
    if exe is None:
        return ()
    out = subprocess.run([exe, "version"], capture_output=True, text=True, check=False)
    return tuple(int(n) for n in re.findall(r"\d+", out.stdout)[:3])  # packages may add a suffix


def blender() -> str:
    """The Blender executable: $BEACON_BLENDER, the macOS app, or `blender` on PATH."""
    for candidate in (os.environ.get("BEACON_BLENDER"), "/Applications/Blender.app/Contents/MacOS/Blender"):
        if candidate and Path(candidate).exists():
            return candidate
    return shutil.which("blender") or "blender"


def blender_version() -> tuple[int, ...]:
    """`(5, 3, 0)` from `Blender 5.3.0`, or an empty tuple when Blender is missing."""
    try:
        out = subprocess.run([blender(), "--version"], capture_output=True, text=True, check=False).stdout
    except FileNotFoundError:
        return ()
    return tuple(int(n) for n in out.split()[1].split(".")) if out.startswith("Blender ") else ()


def blender_datafiles() -> Path:
    """Blender's bundled data files (studio HDRIs): <resources>/<major.minor>/datafiles."""
    exe = Path(blender()).resolve()
    version = ".".join(map(str, blender_version()[:2]))
    for root in (exe.parent.parent / "Resources", exe.parent, Path("/usr/share/blender")):
        if (root / version / "datafiles").is_dir():
            return root / version / "datafiles"
    raise RuntimeError(f"Blender {version} data files not found next to {exe}")


def configure() -> None:
    shared = kicad_shared_dir()
    for v in ("", "5", "6", "7", "8", "9", "10"):
        os.environ.setdefault(f"KICAD{v}_SYMBOL_DIR", str(shared / "symbols"))
        os.environ.setdefault(f"KICAD{v}_FOOTPRINT_DIR", str(shared / "footprints"))


configure()
