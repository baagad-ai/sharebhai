import subprocess
import sys
import tempfile
from pathlib import Path

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

root = Path(__file__).resolve().parent.parent
source = root / "node_modules/@fontsource-variable/outfit/files/outfit-latin-wght-normal.woff2"
target = root / "src/phone/fonts/outfit-phone-subset.woff2"
unicodes = "U+0020-007E,U+00B7,U+2026,U+203A"

target.parent.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    ranged = Path(tmp) / "ranged.ttf"
    font = TTFont(source)
    instancer.instantiateVariableFont(font, {"wght": (400, 600)}, inplace=True)
    font.flavor = None
    font.save(ranged)
    subprocess.run(
        [sys.executable, "-m", "fontTools.subset", str(ranged), f"--unicodes={unicodes}", "--flavor=woff2", f"--output-file={target}"],
        check=True,
    )
print(f"{target.name}: {target.stat().st_size} bytes from {source.stat().st_size}")
