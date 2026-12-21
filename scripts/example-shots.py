#!/usr/bin/env python3
"""Screenshots of one component's examples, for its docs page.

    scripts/example-shots.py NAME

Runs each example in crates/i3tui-components/examples/NAME/ in a real
terminal (qterminal) on a virtual X display of its own, so nothing shows
on yours, presses the keys its `//! shot:` line asks for, and saves the
window as docs/img/examples/NAME-WHICH.png. Then it writes those pictures,
each under its example's first doc paragraph, into the Examples section
of docs/components/NAME.md, between the `<!-- examples -->` marks, which
it adds before Options the first time.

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
PICTURES = ROOT / "docs/img/examples"
PAGES = ROOT / "docs/components"
TOOLS = ["Xvfb", "qterminal", "xdotool", "import"]

START = "<!-- examples: made by make screenshots from the component's examples -->"
END = "<!-- /examples -->"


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


def about(source):
    """The example's first doc paragraph, without how to run it."""
    lines = []
    for line in source.splitlines():
        if not line.startswith("//!"):
            break
        text = line[3:].strip()
        if not text:
            if lines:
                break
            continue
        lines.append(text)
    text = " ".join(lines)
    text = re.sub(r"\s*`make[^`]*`[^.;]*[.;]?", "", text)
    text = re.sub(r"\s*`q` quits\.?", "", text)
    return text.strip().rstrip(";,")


class Screen:
    """A virtual X display, and a qterminal set up the same every time."""

    def __init__(self):
        self.display = free_display()
        self.home = Path(tempfile.mkdtemp(prefix="i3tui-shots-"))
        config = self.home / "qterminal.org"
        config.mkdir()
        ini = configparser.ConfigParser()
        ini.optionxform = str
        ini["General"] = {
            "AskOnExit": "false",
            "HideTabBarWithOneTab": "true",
            "MenuVisible": "false",
            "ScrollbarPosition": "0",
            "TerminalMargin": "0",
            "TerminalTransparency": "0",
            "KeyboardCursorBlink": "false",
            "showTerminalSizeHint": "false",
            "colorScheme": "Kali-Dark",
            "fontFamily": "Fira Code",
            "fontSize": "12",
        }
        with open(config / "qterminal.ini", "w") as f:
            ini.write(f)
        self.env = dict(os.environ, DISPLAY=self.display, XDG_CONFIG_HOME=str(self.home))
        self.env.pop("WAYLAND_DISPLAY", None)
        self.xvfb = subprocess.Popen(
            ["Xvfb", self.display, "-screen", "0", "2400x1600x24", "-nolisten", "tcp"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        time.sleep(1)
        self.cell = self.measure()

    def close(self):
        self.xvfb.terminate()
        self.xvfb.wait()
        shutil.rmtree(self.home, ignore_errors=True)

    def xdo(self, *args):
        return subprocess.run(
            ["xdotool", *args], env=self.env, capture_output=True, text=True
        ).stdout.strip()

    def open(self, command, size=None):
        """A qterminal running `command`, its window id."""
        before = set(self.xdo("search", "--class", "qterminal").split())
        proc = subprocess.Popen(
            ["qterminal", "-e", command],
            env=self.env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        for _ in range(50):
            time.sleep(0.1)
            now = set(self.xdo("search", "--onlyvisible", "--class", "qterminal").split())
            new = now - before
            if new:
                window = sorted(new)[-1]
                if size:
                    self.xdo("windowsize", window, str(size[0]), str(size[1]))
                return proc, window
        proc.kill()
        fail("qterminal didn't open a window")

    def measure(self):
        """A cell's width and height in pixels, from a window of known size."""
        out = self.home / "size"
        proc, window = self.open(f"sh -c 'sleep 0.6; stty size > {out}; sleep 0.3'", (1000, 1000))
        proc.wait(timeout=10)
        rows, cols = map(int, out.read_text().split())
        return 1000 / cols, 1000 / rows

    def shoot(self, binary, cols, rows, wait, then, keys, picture):
        cw, ch = self.cell
        size = (int(cols * cw) + 1, int(rows * ch) + 1)
        proc, window = self.open(str(binary), size)
        time.sleep(wait)
        for key in keys:
            self.xdo("key", "--window", window, key)
            time.sleep(0.15)
        time.sleep(then)
        subprocess.run(["import", "-window", window, str(picture)], env=self.env, check=True)
        proc.kill()
        proc.wait()


def section(name, shots):
    out = [START, ""]
    for which, text, picture in shots:
        out.append(f"### {which.replace('_', ' ')}")
        out.append("")
        if text:
            out.append(text)
            out.append("")
        out.append(f"![{name} {which}](../img/examples/{picture.name})")
        out.append("")
        out.append(f"`make preview C={name} E={which}`, or `make {which}` in `crates/i3tui-components/examples/{name}/`.")
        out.append("")
    out.append(END)
    return "\n".join(out)


def write_page(name, shots):
    page = PAGES / f"{name.replace('_', '-')}.md"
    if not page.exists():
        print(f"no {page.relative_to(ROOT)}: the pictures are made, no page took them")
        return
    text = page.read_text()
    body = section(name, shots)
    if START in text and END in text:
        before, rest = text.split(START, 1)
        after = rest.split(END, 1)[1]
        text = before + body + after
    elif "\n## Options" in text:
        text = text.replace("\n## Options", f"\n## Examples\n\n{body}\n\n## Options", 1)
    else:
        text = text.rstrip("\n") + f"\n\n## Examples\n\n{body}\n"
    page.write_text(text)
    print(page.relative_to(ROOT))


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
    build = ["cargo", "build", "-q", "-p", "i3tui-components"]
    for example in examples:
        build += ["--example", example]
    subprocess.run(build, cwd=ROOT, check=True)
    PICTURES.mkdir(parents=True, exist_ok=True)
    screen = Screen()
    shots = []
    try:
        for source, example in zip(sources, examples):
            code = source.read_text()
            cols, rows, wait, then, keys = shot_line(code)
            picture = PICTURES / f"{example}.png"
            screen.shoot(
                ROOT / "target/debug/examples" / example, cols, rows, wait, then, keys, picture
            )
            print(picture.relative_to(ROOT))
            shots.append((source.stem, about(code), picture))
    finally:
        screen.close()
    write_page(name, shots)


if __name__ == "__main__":
    main()
