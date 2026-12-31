"""Exercise the GTK frame inside an isolated window manager."""

import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

assert "gen-cypher-desktop-display-" in os.environ["HOME"] and os.environ["DISPLAY"] != ":0"


def xdo(*args):
    return subprocess.check_output(["xdotool", *map(str, args)], text=True).strip()


def geometry(wid):
    out = dict(line.split("=", 1) for line in xdo("getwindowgeometry", "--shell", wid).splitlines())
    return tuple(int(out[k]) for k in ("X", "Y", "WIDTH", "HEIGHT"))


def eventually(predicate, description):
    for _ in range(60):
        if predicate():
            return
        time.sleep(0.08)
    raise RuntimeError(description)


def test_window(app):
    wid = xdo("search", "--sync", "--onlyvisible", "--name", "^Gen-Cypher Desktop$").splitlines()[0]
    time.sleep(1.6)
    xdo("windowactivate", "--sync", wid)
    x, y, width, height = geometry(wid)

    def click(x, y, count=1):
        xdo("mousemove", "--window", wid, x, y, "click", "--repeat", count, "--delay", "85", "1")

    xdo(
        "mousemove",
        "--window",
        wid,
        205,
        34,
        "mousedown",
        "1",
        "sleep",
        "0.12",
        "mousemove_relative",
        "12",
        "12",
        "sleep",
        "0.12",
        "mousemove_relative",
        "17",
        "17",
        "sleep",
        "0.15",
        "mouseup",
        "1",
    )
    eventually(lambda: geometry(wid)[:2] != (x, y), "titlebar did not move")
    time.sleep(0.45)
    click(230, 34, 2)
    eventually(lambda: geometry(wid)[2] > width, "double-click did not maximize")
    time.sleep(0.5)
    click(geometry(wid)[2] - 67, 33)
    eventually(lambda: geometry(wid)[2] == width, "restore control failed")
    time.sleep(0.5)
    click(width - 108, 36)
    eventually(
        lambda: "_NET_WM_STATE_HIDDEN"
        in subprocess.check_output(["xprop", "-id", wid, "_NET_WM_STATE"], text=True),
        "minimize control failed",
    )
    xdo("windowmap", wid, "windowactivate", "--sync", wid)
    time.sleep(0.45)
    click(width - 33, 36)
    assert app.wait(timeout=4) == 0
    print("GTK move, maximize, restore, minimize and close passed", flush=True)


tools = Path("target/test-tools").resolve()
args = ["openbox", "--sm-disable"]
if (tools / "rc.xml").exists():
    args += ["--config-file", str(tools / "rc.xml")]
if shutil.which("openbox"):
    wm = subprocess.Popen(
        args, env=dict(os.environ, XDG_DATA_DIRS=str(tools / "share") + ":/usr/share")
    )
    try:
        time.sleep(0.7)
        assert wm.poll() is None
        app = subprocess.Popen([sys.argv[1]])
        try:
            test_window(app)
        finally:
            if app.poll() is None:
                app.terminate()
            app.wait(timeout=5)
    finally:
        wm.terminate()
        wm.wait(timeout=5)
else:
    print("Window-manager test skipped (openbox absent)", flush=True)
