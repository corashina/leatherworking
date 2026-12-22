"""Makes the small pictures for the tool book. Needs Pillow.

Usage: python3 crates/tool_models/pictures/make.py <tool id or all>...
"""
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image

SIZE = (480, 320)
# More colours look a little better, but the files become larger.
COLOURS = 96

here = Path(__file__).resolve().parent
with tempfile.TemporaryDirectory() as temp:
    preview = ["cargo", "run", "-q", "-p", "tool_models", "--example", "preview", "--"]
    twice = f"{SIZE[0] * 2}x{SIZE[1] * 2}"
    options = ["--only", "rest", "--size", twice, "--out", temp]
    subprocess.run(preview + sys.argv[1:] + options, cwd=here, check=True)
    for file in sorted(Path(temp).glob("*-rest.png")):
        small = Image.open(file).convert("RGB").resize(SIZE, Image.LANCZOS)
        small = small.quantize(COLOURS, kmeans=4, dither=Image.Dither.NONE)
        small.save(here / file.name.replace("-rest", ""), optimize=True)
