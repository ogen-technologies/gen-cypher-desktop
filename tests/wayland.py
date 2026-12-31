"""Check the desktop ID actually sent to a private, headless Wayland compositor."""

import os
from pathlib import Path
import re
import selectors
import subprocess
import sys
import time

runtime = Path(os.environ["XDG_RUNTIME_DIR"])
assert runtime == Path.home() and runtime.name.startswith("gen-cypher-desktop-display-")
assert "DISPLAY" not in os.environ and "WAYLAND_DISPLAY" not in os.environ
assert os.environ["DBUS_SESSION_BUS_ADDRESS"]

launcher, compositor = sys.argv[1:]
socket = "wayland-gcd"
desktop = Path("scripts/com.ogen.GenCypherDesktop.desktop")
assert desktop.is_file()
if Path(compositor).name == "weston":
    command = [compositor, "--backend=headless-backend.so", "--socket=" + socket, "--idle-time=0"]
else:
    command = [
        compositor,
        "--headless",
        "--wayland",
        "--no-x11",
        "--virtual-monitor=1280x900",
        "--wayland-display=" + socket,
    ]


def stop(child):
    if child.poll() is None:
        child.terminate()
        try:
            child.wait(timeout=3)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()


def window_id(app):
    # Only retain the application ID and title match, never a protocol dump.
    ids = {}
    window = None
    data = b""
    deadline = time.monotonic() + 12
    with selectors.DefaultSelector() as selector:
        selector.register(app.stderr, selectors.EVENT_READ)
        while time.monotonic() < deadline:
            if not selector.select(0.25):
                continue
            block = os.read(app.stderr.fileno(), 16384)
            if not block:
                break
            lines = (data + block).split(b"\n")
            data = lines.pop()
            for line in lines:
                msg = re.search(rb'xdg_toplevel[@#](\d+)\.set_(app_id|title)\("([^"]*)"', line)
                if not msg:
                    continue
                handle, field, value = msg.groups()
                if field == b"app_id":
                    ids[handle] = value.decode()
                elif value == b"Gen-Cypher Desktop":
                    window = handle
                if window in ids:
                    return ids[window]
    raise AssertionError("Missing Wayland title or app_id on the desktop window")


server = subprocess.Popen(command, env=dict(os.environ, GSETTINGS_BACKEND="memory"))
try:
    for _ in range(120):
        if server.poll() is not None:
            raise RuntimeError("The test compositor exited")
        if (runtime / socket).is_socket():
            break
        time.sleep(0.1)
    else:
        raise RuntimeError("No Wayland socket in the isolated runtime directory")
    app = subprocess.Popen(
        [launcher],
        stderr=subprocess.PIPE,
        env=dict(os.environ, WAYLAND_DISPLAY=socket, WAYLAND_DEBUG="client"),
    )
    try:
        actual = window_id(app)
        assert actual == desktop.stem, (actual, desktop.stem)
        print("Wayland app_id matches", desktop.name, flush=True)
    finally:
        stop(app)
finally:
    stop(server)
