"""Run only from the isolated Xvfb fixture in linux.test.mjs."""

import fcntl
import json
import os
import select
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import time
import wave
from pathlib import Path

from PIL import Image, ImageGrab

assert os.environ["DISPLAY"] != ":0" and "gen-cypher-desktop-display-" in os.environ["HOME"]


def screenshot(name):
    bounds = (
        (0, 0, 1160, 780) if name in {"gtk", "gtk-create", "gtk-keys", "gtk-initialized"} else None
    )
    ImageGrab.grab(bbox=bounds, xdisplay=os.environ["DISPLAY"]).save(
        "target/visual/" + name + ".png"
    )


def find_window(title):
    for _ in range(110):
        query = subprocess.run(
            ["xdotool", "search", "--onlyvisible", "--name", title],
            stdout=subprocess.PIPE,
            text=True,
        )
        if query.returncode == 0:
            return query.stdout.splitlines()[0]
        if title == "^Gen-Cypher Desktop$" and app.poll() is not None:
            raise RuntimeError("The desktop process exited prematurely")
        time.sleep(0.1)
    screenshot("gtk-error")
    raise RuntimeError("Window did not appear " + title)


def interact(*args):
    subprocess.run(["xdotool", *args], check=True)


def pattern_columns(window):
    # The grid is centered. Its window width depends on the theme and title.
    geometry = subprocess.check_output(
        ["xdotool", "getwindowgeometry", "--shell", window], text=True
    )
    width = int(dict(line.split("=", 1) for line in geometry.splitlines())["WIDTH"])
    return [width // 2 + offset for offset in (-108, -36, 36, 108)]


def child_stats(pid):
    root = Path("/proc") / str(pid)
    status = dict(
        line.split(":", 1) for line in (root / "status").read_text().splitlines() if ":" in line
    )
    assert status["Seccomp"].strip() == "2" and status["NoNewPrivs"].strip() == "1", status["Name"]
    yield status["Name"].strip()
    for tid in (root / "task").iterdir():
        try:
            for child in (tid / "children").read_text().split():
                yield from child_stats(child)
        except FileNotFoundError:
            continue


def wait_for_signal(color, name):
    # Actual GTK rendering. Check the indicator, not any status inside WebKit.
    for _ in range(50):
        region = ImageGrab.grab(bbox=(780, 15, 974, 60), xdisplay=os.environ["DISPLAY"])
        if any(c[:3] == color for _, c in region.getcolors(100000)):
            # Allow the WebKit view to paint as well, including on engine failure.
            body = ImageGrab.grab(bbox=(45, 80, 1100, 400), xdisplay=os.environ["DISPLAY"])
            if body.convert("L").getextrema()[1] > 170:
                screenshot(name)
                return
        time.sleep(0.1)
    screenshot(name + "-error")
    raise AssertionError("Expected network status " + name)


fixture = os.path.join(os.environ["HOME"], "files")
os.mkdir(fixture)
original = os.path.join(fixture, "original.txt")
with open(original, "wb") as file:
    file.write(b"unchanged")
service = subprocess.Popen(
    ["gnome-keyring-daemon", "--foreground", "--unlock", "--components=secrets"],
    stdin=subprocess.PIPE,
    stdout=subprocess.DEVNULL,
)
service.stdin.write(b"only this disposable login fixture")
service.stdin.close()
app = subprocess.Popen([sys.argv[2]], cwd=fixture)
try:
    wid = find_window("^Gen-Cypher Desktop$")
    time.sleep(2.5)
    wait_for_signal((126, 230, 186), "gtk")
    processes = set(child_stats(app.pid))
    assert all(
        any(name.startswith(prefix) for name in processes)
        for prefix in ("WebKitNetworkPr", "WebKitWebProces")
    ), processes
    interact("windowfocus", wid, "mousemove", "920", "35", "click", "1")
    time.sleep(0.45)
    screenshot("gtk-network")
    interact("key", "Escape", "mousemove", "675", "163")
    time.sleep(0.25)
    assert app.poll() is None
    interact("windowfocus", wid, "key", "ctrl+3")
    time.sleep(0.5)
    screenshot("gtk-security")
    interact("key", "ctrl+1")
    time.sleep(0.3)
    subprocess.run(
        ["xdotool", "windowfocus", wid, "mousemove", "898", "326", "click", "1"], check=True
    )
    time.sleep(0.4)
    subprocess.run(["xdotool", "type", "Voyages"], check=True)
    interact("key", "Tab", "Left", "shift+Tab", "End")
    time.sleep(0.2)
    screenshot("gtk-create")
    subprocess.run(["xdotool", "key", "Return"], check=True)
    time.sleep(0.6)
    screenshot("gtk-initialized")
    interact("windowfocus", wid, "key", "ctrl+o")
    chooser = find_window("Ajouter des fichiers")
    time.sleep(0.6)
    interact(
        "windowfocus",
        "--sync",
        chooser,
        "mousemove",
        "--window",
        chooser,
        "242",
        "91",
        "click",
        "--repeat",
        "2",
        "--delay",
        "100",
        "1",
    )
    time.sleep(0.9)
    interact("windowfocus", wid, "key", "ctrl+Return")
    time.sleep(0.3)
    screenshot("gtk-backup-first")
    assert os.path.exists(original) and not os.path.exists(original + ".gcypher")
    interact("windowfocus", wid, "mousemove", "--window", wid, "966", "230", "click", "1")
    export = find_window("Exporter les cl")
    time.sleep(0.4)
    interact("windowfocus", "--sync", export, "key", "ctrl+a")
    ui_export = os.path.join(os.environ["HOME"], "local.kring")
    interact("type", ui_export)
    time.sleep(0.3)
    interact("key", "Return")
    password_dialog = find_window("Protéger l")
    time.sleep(0.3)
    screenshot("gtk-password")
    interact("windowfocus", "--sync", password_dialog, "type", "testphrase123456")
    interact("key", "Tab")
    interact("type", "testphrase123456")
    interact("key", "Return")
    for _ in range(60):
        if os.path.exists(ui_export):
            break
        time.sleep(0.1)
    assert os.path.exists(ui_export)
    with open(ui_export, "rb") as saved:
        assert saved.read(8) == b"KRYRNG01"
    time.sleep(1)
    with open(original, "rb") as file:
        assert file.read() == b"unchanged"
    assert not os.path.exists(original + ".gcypher")
    screenshot("gtk-before-replace")
    interact("windowfocus", wid, "mousemove", "--window", wid, "865", "675", "click", "1")
    time.sleep(0.4)
    screenshot("gtk-chosen")
    interact("windowfocus", wid, "key", "ctrl+Return")
    confirmed = find_window("Remplacer les originaux")
    time.sleep(0.3)
    interact("windowfocus", confirmed, "key", "Return")
    time.sleep(0.4)
    assert os.path.exists(original) and not os.path.exists(original + ".gcypher")
    # A priority lock must unwind the nested GTK confirmation and the picker.
    interact("windowfocus", wid, "mousemove", "--window", wid, "865", "675", "click", "1")
    time.sleep(0.35)
    interact("windowfocus", wid, "key", "ctrl+Return")
    confirmed = find_window("Remplacer les originaux")
    interact("windowfocus", "--sync", confirmed, "key", "ctrl+l")
    time.sleep(0.7)
    assert os.path.exists(original) and not os.path.exists(original + ".gcypher")
    interact("windowfocus", wid, "key", "ctrl+o")
    chooser = find_window("Ajouter des fichiers")
    interact("windowfocus", "--sync", chooser, "key", "ctrl+l")
    time.sleep(0.6)
    interact("windowfocus", wid, "key", "ctrl+equal", "ctrl+minus", "ctrl+0")
    interact("windowfocus", wid, "key", "ctrl+2")
    time.sleep(0.4)
    screenshot("gtk-keys")
    interact("windowfocus", wid, "key", "ctrl+l")
    time.sleep(0.8)
    screenshot("gtk-lock")
    interact("windowfocus", wid, "key", "ctrl+4")
    time.sleep(0.5)
    screenshot("gtk-library")
    interact("key", "Tab", "Tab", "Return")
    time.sleep(0.3)
    interact("type", "Family")
    interact("key", "Return")
    pattern = find_window("Gen-Cypher Desktop .*Schéma du profil")
    time.sleep(0.4)
    screenshot("gtk-pattern")
    sequence = [
        "space",
        "Right",
        "space",
        "Right",
        "space",
        "Right",
        "space",
        "Down",
        "space",
        "Left",
        "space",
        "Left",
        "space",
        "Left",
        "space",
        "Return",
    ]
    interact("windowfocus", pattern, "key", *sequence)
    time.sleep(0.3)
    interact("key", *sequence)
    time.sleep(1.7)
    screenshot("gtk-profile-created")
    assert len(list((Path(os.environ["XDG_DATA_HOME"]) / "gen-cypher-desktop").glob("*.kpf"))) == 1
    interact("windowfocus", wid, "key", "ctrl+l")
    time.sleep(0.8)
    interact("key", "ctrl+4")
    time.sleep(0.5)
    screenshot("gtk-profile-locked")
    interact("windowfocus", wid, "key", "Tab", "Return")
    pattern = find_window("Gen-Cypher Desktop .*Schéma du profil")
    interact("windowfocus", pattern)
    time.sleep(0.4)
    columns = pattern_columns(pattern)
    for y, row in [(229, columns), (301, reversed(columns))]:
        for x in row:
            interact("mousemove", "--window", pattern, str(x), str(y), "click", "1")
    interact("key", "Return")
    time.sleep(1.3)
    screenshot("gtk-profile-reopened")
    assert (
        subprocess.run(
            [
                "xdotool",
                "search",
                "--onlyvisible",
                "--name",
                "Gen-Cypher Desktop .*Schéma du profil",
            ],
            capture_output=True,
        ).returncode
        != 0
    )
    # Lock while the native pattern dialog owns the focus, then use a fast drag.
    for cancel in (True, False):
        if cancel:
            interact("windowfocus", wid, "key", "ctrl+l")
        time.sleep(0.8)
        interact("windowfocus", wid, "key", "ctrl+4")
        time.sleep(0.5)
        interact("key", "Tab", "Return")
        pattern = find_window("Gen-Cypher Desktop .*Schéma du profil")
        time.sleep(0.3)
        interact("windowfocus", pattern)
        if cancel:
            interact("key", "space", "ctrl+l")
        else:
            columns = pattern_columns(pattern)
            left, right = columns[0], columns[-1]
            interact("mousemove", "--window", pattern, str(left), "229", "mousedown", "1")
            for x, y in [(right, 229), (right, 301), (left, 301)]:
                time.sleep(0.12)
                interact("mousemove", "--window", pattern, str(x), str(y))
            interact("mouseup", "1", "key", "Return")
        time.sleep(1.3)
        assert (
            subprocess.run(
                [
                    "xdotool",
                    "search",
                    "--onlyvisible",
                    "--name",
                    "Gen-Cypher Desktop .*Schéma du profil",
                ],
                capture_output=True,
            ).returncode
            != 0
        )
    screenshot("gtk-profile-drag")

    # Compare the profile identity area. The window chrome and pointer may differ.
    def profile_area(stage):
        with Image.open("target/visual/gtk-profile-" + stage + ".png") as image:
            return image.crop((70, 210, 270, 280)).tobytes()

    assert profile_area("created") != profile_area("locked")
    assert profile_area("created") == profile_area("reopened") == profile_area("drag")
    # Freeze only the engine of this disposable desktop, with an open profile.
    # Pin its identity before sending any signal. Lock must time out, close
    # the engine and revoke network evidence even if it cannot reply.
    children = Path(f"/proc/{app.pid}/task/{app.pid}/children").read_text().split()
    engines = [
        pid
        for pid in children
        if (Path("/proc") / pid / "cmdline").read_bytes().endswith(b"\0--engine\0")
    ]
    assert len(engines) == 1
    pid = int(engines[0])
    handle = os.pidfd_open(pid)
    try:
        proc = Path("/proc") / str(pid)
        assert f"PPid:\t{app.pid}\n" in (proc / "status").read_text()
        assert (proc / "cmdline").read_bytes().endswith(b"\0--engine\0")
        signal.pidfd_send_signal(handle, signal.SIGSTOP)
        interact("windowfocus", wid, "key", "ctrl+l")
        terminated = select.poll()
        terminated.register(handle, select.POLLIN)
        assert terminated.poll(16000), "Lock failed to stop an unresponsive engine"
        # Let the asynchronous WebKit message replace the locked workspace.
        time.sleep(0.4)
        wait_for_signal((255, 140, 145), "gtk-timeout")
    finally:
        os.close(handle)
    interact("windowfocus", wid)
    interact("key", "ctrl+q")
    assert app.wait(timeout=5) == 0
finally:
    if app.poll() is None:
        app.terminate()
    app.wait(timeout=4)


# Inherit one unconnected UDP descriptor. No traffic, bind or DNS is needed.
# Holding the startup lock in the second run prevents engine initialization.
with (
    socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as existing,
    open(Path(os.environ["XDG_DATA_HOME"]) / "gen-cypher-desktop" / ".lock", "rb") as lockfile,
):
    for failure in (False, True):
        if failure:
            fcntl.flock(lockfile, fcntl.LOCK_EX | fcntl.LOCK_NB)
        app = subprocess.Popen(
            [sys.argv[1]], cwd=fixture, pass_fds=() if failure else (existing.fileno(),)
        )
        try:
            wid = find_window("^Gen-Cypher Desktop$")
            if failure:
                wait_for_signal((255, 140, 145), "gtk-unavailable")
            else:
                wait_for_signal((255, 191, 105), "gtk-partial")
            interact("windowfocus", wid, "key", "ctrl+q")
            assert app.wait(timeout=6) == 0
        finally:
            if app.poll() is None:
                app.terminate()
            app.wait(timeout=4)

# Use a private, disposable home to drive the real engine and its renderer.
folder = Path(tempfile.mkdtemp(dir=os.environ["HOME"]))
clear = folder / "sources"
clear.mkdir()
here = folder / "sealed"
here.mkdir()
restore = folder / "restored"
restore.mkdir()
(clear / "note.txt").write_text(
    "Bonjour le monde !\nTexte de test \u2014 Gen-Cypher Desktop.\n" * 6
)
for ext in ["png", "jpg", "gif", "webp", "pdf"]:
    Image.new("RGB", (75, 100), (58, 135, 192)).save(clear / ("test." + ext))
with wave.open(str(clear / "silence.wav"), "wb") as sound:
    sound.setparams((1, 2, 8000, 0, "NONE", "NONE"))
    sound.writeframes(bytes(16000))
subprocess.run(
    [
        "ffmpeg",
        "-v",
        "error",
        "-f",
        "lavfi",
        "-i",
        "color=c=blue:s=240x135:r=3",
        "-t",
        "2",
        "-c:v",
        "libvpx",
        str(clear / "test.webm"),
    ],
    check=True,
)
parent, child = socket.socketpair()
parent.settimeout(15)
engine = subprocess.Popen([sys.argv[1], "--engine"], stdin=child)
child.close()


revision = 0


def send(op, paths=(), password=b"", **kwargs):
    body = json.dumps(
        dict(revision=revision, action=dict(op=op, **kwargs), paths=list(map(str, paths)))
    ).encode()
    parent.sendall(struct.pack(">I", len(body)) + body + password.ljust(1025, b"\0"))


def next_event():
    size = parent.recv(4, socket.MSG_WAITALL)
    assert len(size) == 4, "Lost engine connection"
    return json.loads(parent.recv(struct.unpack(">I", size)[0], socket.MSG_WAITALL))


def state(*, expect_error=False):
    global revision
    while True:
        e = next_event()
        if e["kind"] == "state":
            revision = e["revision"]
            assert e["error"] is expect_error, str(e)
            assert e["networkVerified"] and e["localDescriptors"]
            return e
        assert e["kind"] != "fatal", str(e)


def batch(mode, ids, paths=(), profile=""):
    send("init")
    epoch = state()["work"]["epoch"]
    send("prepareBatch", mode=mode, ids=ids, epoch=epoch, profile=profile)
    plan = state()["batch"]
    assert plan["mode"] == mode and [e["id"] for e in plan["entries"]] == ids
    send("executeBatch", paths, id=plan["token"])


try:
    send("session")
    assert state()["ring"]["id"] == "temp"
    for params in ({"keyBytes": 0}, {"keyBytes": 31}, {"keyBytes": 48}, {"keyBytes": 65}):
        send("generate", name="Invalid", **params)
        assert state(expect_error=True)["ring"]["keys"] == []
    send("import", [ui_export], b"testphrase123456")
    imported = state()
    assert imported["ring"]["keys"][0]["name"] == "Voyages"
    assert imported["ring"]["keys"][0]["bytes"] == 32
    key = imported["key"]
    assert key
    portable = folder / "export.kkey"
    password = b"test-only passphrase"
    send("export", [portable], password, id=key)
    assert state()["ring"]["keys"][0]["saved"]
    assert portable.stat().st_mode & 0o077 == 0
    send("add", sorted(clear.iterdir()))
    source_files = state()["files"]
    assert len(source_files) == 8
    batch("copy", [f["id"] for f in source_files], [here])
    assert all(f["status"] == "done" for f in state()["files"] if not f["encrypted"])
    parent.sendall(struct.pack(">I", 4) + b"lock")
    locked = state()
    assert locked["lockAck"]
    assert locked["ring"] is None and not locked["files"] and not locked["key"]
    send("session")
    assert state()["ring"]["keys"] == []
    send("import", [portable], password)
    assert state()["key"] == key
    send("add", sorted(here.iterdir()))
    files = state()["files"]
    assert len(files) == 8
    for f in files:
        print("View", f["name"], flush=True)
        batch("preview", [f["id"]])
        wid = find_window("Gen-Cypher Desktop .*Consultation")
        time.sleep(0.8)
        screenshot("view-" + f["name"].split(".")[-2])
        if ".txt." in f["name"]:
            # An idle viewer must answer the watchdog without reporting input.
            deadline = time.monotonic() + 14
            while True:
                event = next_event()
                assert event["kind"] == "progress" and event["phase"] != "viewerInput", event
                if event["phase"] == "viewerHeartbeat":
                    break
                assert time.monotonic() < deadline
        if ".webm." in f["name"]:
            r, g, b = ImageGrab.grab(xdisplay=os.environ["DISPLAY"]).getpixel((480, 360))[:3]
            assert b > 200 and r < 20 and g < 20, "Missing decoded video frame"
        subprocess.run(
            ["xdotool", "windowfocus", "--sync", wid, "sleep", "0.1", "key", "Escape"], check=True
        )
        viewed = state()["work"]["matches"][f["id"]]
        streaming = any(ext in f["name"] for ext in (".webm.", ".wav."))
        assert viewed["complete"] is not streaming
        assert len(list(here.iterdir())) == 8
        assert not list(restore.iterdir())
        assert set(folder.iterdir()) == {clear, restore, here, portable}
    batch("restore", [f["id"] for f in files], [restore])
    state()
    for f in clear.iterdir():
        assert f.read_bytes() == (restore / f.name).read_bytes()
    send("init")
    profile = state()["profiles"][0]
    send("profileOpen", id=profile, password=bytes([1, 2, 3, 4, 8, 7, 6, 5]))
    assert state()["profile"]["name"] == "Family"
    send("librarySave", name="Tests", profile=profile, ids=[f["id"] for f in files])
    stored = state()["profile"]
    assert stored["groups"][0]["name"] == "Tests" and len(stored["files"]) == 8
    batch("preview", [stored["files"][0]["id"]], profile=profile)
    wid = find_window("Gen-Cypher Desktop .*Consultation")
    subprocess.run(
        ["xdotool", "windowfocus", "--sync", wid, "sleep", "0.2", "key", "ctrl+l"], check=True
    )
    locked = state()
    assert locked["profile"] is None
    assert locked["ring"] is None and not locked["files"] and not locked["key"]
finally:
    service.terminate()
    service.wait(timeout=5)
    parent.close()
    engine.wait(timeout=5)

subprocess.run([sys.executable, "-B", "tests/window.py", sys.argv[2]], check=True, timeout=30)
