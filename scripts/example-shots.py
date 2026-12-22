#!/usr/bin/env python3
"""Screenshots of one component's examples, to look at.

    scripts/example-shots.py NAME

Runs each example in crates/i3tui-components/examples/NAME/ in a real
terminal (qterminal) on a virtual X display of its own, so nothing shows
on yours, presses the keys its `//! shot:` line asks for, and saves the
window as target/screenshots/NAME-WHICH.png. The docs don't use them.

An example's shot line, optional:

    //! shot: 80x12 wait: 4 then: 3 keys: Tab j Return

the terminal's columns and rows (80x16 if none), the seconds to let it
start before the keys (1.5 if none), the seconds to let what the keys
started finish before the picture (0.6 if none), and the keys pressed
before the picture, by their xdotool names.

Needs Xvfb, qterminal, xdotool and ImageMagick's import.
"""

import configparser
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXAMPLES = ROOT / "crates/i3tui-components/examples"
PICTURES = ROOT / "target/screenshots"
TOOLS = ["Xvfb", "qterminal", "xdotool", "import"]



def fail(why):
    print(why, file=sys.stderr)
    sys.exit(1)


def free_display():
    for n in range(90, 200):
        if not Path(f"/tmp/.X{n}-lock").exists() and not Path(f"/tmp/.X11-unix/X{n}").exists():
            return f":{n}"
    fail("no free X display between :90 and :199")


def shot_line(source):
    """The columns, rows, waits and keys an example's shot line asks for."""
    cols, rows, wait, then, keys = 80, 16, 1.5, 0.6, []
    for line in source.splitlines():
        m = re.match(
            r"//!\s*shot:\s*(\d+)x(\d+)(?:\s+wait:\s*([\d.]+))?(?:\s+then:\s*([\d.]+))?"
            r"(?:\s+keys:\s*(.*))?$",
            line.strip(),
        )
        if m:
            cols, rows = int(m[1]), int(m[2])
            wait = float(m[3]) if m[3] else wait
            then = float(m[4]) if m[4] else then
            keys = (m[5] or "").split()
    return cols, rows, wait, then, keys


def main():
    if len(sys.argv) != 2:
        fail("scripts/example-shots.py NAME")
    name = sys.argv[1]
    missing = [tool for tool in TOOLS if not shutil.which(tool)]
    if missing:
        fail("needs " + ", ".join(missing))
    sources = sorted((EXAMPLES / name).glob("*.rs"))
    if not sources:
        fail(f"no examples in {(EXAMPLES / name).relative_to(ROOT)}")
    examples = [f"{name}-{s.stem}" for s in sources]
    build = ["cargo", "build", "-q", "-p", "i3tui-components", "--all-features"]
    for example in examples:
        build += ["--example", example]
    subprocess.run(build, cwd=ROOT, check=True)
    PICTURES.mkdir(parents=True, exist_ok=True)
    screen = Screen()
    try:
        for source, example in zip(sources, examples):
            code = source.read_text()
            cols, rows, wait, then, keys = shot_line(code)
            picture = PICTURES / f"{example}.png"
            screen.shoot(
                ROOT / "target/debug/examples" / example, cols, rows, wait, then, keys, picture
            )
            print(picture.relative_to(ROOT))
    finally:
        screen.close()


if __name__ == "__main__":
    main()
