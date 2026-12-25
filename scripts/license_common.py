"""What the license scripts share."""

import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = "x86_64-pc-windows-msvc"

MIT_START = "Permission is hereby granted"
MIT_END = "DEALINGS IN THE SOFTWARE."


def fail(message):
    sys.exit(f"error: {message}")


def output_of(*command):
    result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, encoding="utf-8")
    if result.returncode != 0:
        fail(f"{Path(command[0]).name} failed, see above")
    return result.stdout


def normalized(text):
    return " ".join(text.split())


def mit_text():
    """The MIT license without its copyright line, from our own file LICENSE."""
    text = (ROOT / "LICENSE").read_text("utf-8").strip()
    if MIT_START not in text or not normalized(text).endswith(MIT_END):
        fail("LICENSE is not the MIT license")
    return text[text.index(MIT_START) :]


def mit_body():
    return normalized(mit_text())
