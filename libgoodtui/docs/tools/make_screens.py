#!/usr/bin/env python3
"""Capture real libgoodtui screens from tmux and paste them into the docs.

Any Markdown page under docs/ can contain

    <!-- screen:menu -->
    <!-- /screen -->

and this script fills the space between the markers with the captured screen.

Usage (from the repo root): make docs-screens
Needs tmux and a built build/libgoodtui.a.
"""
import html, os, re, subprocess, sys, time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
DOCS = os.path.join(ROOT, "docs")
SHOT = os.path.join(ROOT, "build", "shot")
COLS, ROWS = 72, 17
# Classic VGA palette: the look raspi-config has on a Linux console.
PAL = ["#000000", "#aa0000", "#00aa00", "#aa5500", "#0000aa", "#aa00aa", "#00aaaa", "#aaaaaa",
       "#555555", "#ff5555", "#55ff55", "#ffff55", "#5555ff", "#ff55ff", "#55ffff", "#ffffff"]
WIDGETS = {  # name: (keys to press before capturing, background color index)
    "menu": ([], 4), "msgbox": ([], 4), "yesno": ([], 4), "input": ([], 4),
    "password": ([], 4), "checklist": (["Down"], 4), "radiolist": ([], 4),
    "textbox": (["Down", "Down"], 4), "gauge": ([], 4), "infobox": ([], 4),
    "theme": ([], 0),
}


def to_html(ansi, pad):
    fg, bg, bold, rev = 7, 0, False, False
    out = []
    lines = (ansi.split("\n") + [""] * ROWS)[:ROWS]
    for line in lines:
        cells, width = [], 0
        for m in re.finditer(r"\x1b\[([0-9;]*)m|([^\x1b]+)", line):
            if m.group(1) is not None:
                codes = [int(c) for c in m.group(1).split(";") if c] or [0]
                for c in codes:
                    if c == 0: fg, bg, bold, rev = 7, 0, False, False
                    elif c == 1: bold = True
                    elif c == 7: rev = True
                    elif c == 22: bold = False
                    elif c == 27: rev = False
                    elif 30 <= c <= 37: fg = c - 30
                    elif 40 <= c <= 47: bg = c - 40
                    elif 90 <= c <= 97: fg = c - 90 + 8
                    elif 100 <= c <= 107: bg = c - 100 + 8
                    elif c == 39: fg = 7
                    elif c == 49: bg = 0
            else:
                width += len(m.group(2))
                f = fg + 8 if bold and fg < 8 else fg
                f, b = (bg, f) if rev else (f, bg)
                cells.append(f'<span style="color:{PAL[f]};background:{PAL[b]}">'
                             f"{html.escape(m.group(2))}</span>")
        if width < COLS:  # tmux trims trailing cells; they are background
            cells.append(f'<span style="background:{PAL[pad]}">{" " * (COLS - width)}</span>')
        out.append("".join(cells))
    return '<pre class="gt-screen">' + "\n".join(out) + "</pre>\n"


def tmux(*a):
    return subprocess.run(["tmux", *a], check=True, capture_output=True, text=True).stdout


def main():
    screens = {}
    for name, (keys, pad) in WIDGETS.items():
        tmux("new-session", "-d", "-s", "gtshot", "-x", str(COLS), "-y", str(ROWS),
             f"TERM=xterm-256color LANG=C.UTF-8 NCURSES_NO_UTF8_ACS=1 {SHOT} {name}")
        time.sleep(0.5)
        for k in keys:
            tmux("send-keys", "-t", "gtshot", k)
            time.sleep(0.15)
        time.sleep(0.3)
        ansi = tmux("capture-pane", "-p", "-e", "-t", "gtshot")
        subprocess.run(["tmux", "kill-session", "-t", "gtshot"], capture_output=True)
        screens[name] = to_html(ansi, pad)

    marker = re.compile(r"(<!-- screen:(\w+) -->\n).*?(<!-- /screen -->)", re.S)
    for dirpath, _, files in os.walk(DOCS):
        for fn in files:
            if not fn.endswith(".md"):
                continue
            path = os.path.join(dirpath, fn)
            text = open(path, encoding="utf-8").read()
            new = marker.sub(lambda m: m.group(1) + "\n" + screens[m.group(2)] + "\n" + m.group(3), text)
            if new != text:
                open(path, "w", encoding="utf-8").write(new)
                print("updated", os.path.relpath(path, ROOT))


if __name__ == "__main__":
    sys.exit(main())
