"""Native pause, pattern resume and priority lock on an isolated X11 desktop."""

from contextlib import contextmanager
import json
import os
from pathlib import Path
import socket
import struct
import subprocess
import sys
import time

from PIL import ImageGrab

assert Path.home().name.startswith("gen-cypher-desktop-display-")
assert os.environ["DISPLAY"] != ":0" and os.environ["DBUS_SESSION_BUS_ADDRESS"]
assert Path(os.environ["XDG_DATA_HOME"]) == Path.home() / "data"
binary = sys.argv[1]
password = b"disposable test phrase"
pattern = bytes([1, 2, 3, 4, 8, 7, 6, 5])


def create_fixture():
    # Use the normal engine to create both enrollments. No test hooks in GTK.
    client, child = socket.socketpair()
    with client, child, subprocess.Popen([binary, "--engine"], stdin=child) as engine:
        child.close()
        client.settimeout(12)
        try:
            revision = 0

            def run(op, secret=b"", paths=(), **fields):
                nonlocal revision
                msg = json.dumps(dict(action=dict(op=op, **fields), revision=revision, paths=list(map(str, paths)))).encode()
                client.sendall(struct.pack(">I", len(msg)) + msg + secret.ljust(1025, b"\0"))
                while True:
                    length, = struct.unpack(">I", client.recv(4, socket.MSG_WAITALL))
                    result = json.loads(client.recv(length, socket.MSG_WAITALL))
                    assert result["kind"] != "fatal", result
                    if result["kind"] == "state":
                        assert not result["error"], result
                        revision = result["revision"]
                        return result

            profile = run("profileNew", pattern, name="Session")["profile"]["id"]
            run("newDesktop", password, name="Essai")
            run("generate", name="Factures", keyBytes=32)
            if "--viewer" in sys.argv:
                note = Path.home() / "note.txt"
                note.write_text("Disposable document")
                state = run("add", paths=[note])
                doc = state["files"][0]["id"]
                batch = run("prepareBatch", mode="copy", ids=[doc], profile=profile, epoch=state["work"]["epoch"])
                result = run("executeBatch", id=batch["batch"]["token"], paths=[Path.home()])
                ids = [f["id"] for f in result["files"] if f["encrypted"]]
                assert len(ids) == 1
                run("librarySave", ids=ids, profile=profile)
        finally:
            client.close()
            engine.wait(timeout=4)


@contextmanager
def silent_shell():
    """Exercise the real engine deadline in parallel with the GTK idle test."""
    if "--idle" not in sys.argv:
        yield
        return
    client, child = socket.socketpair()
    env = dict(os.environ, XDG_DATA_HOME=str(Path.home() / "silent-engine"))
    with client, child, subprocess.Popen([binary, "--engine"], stdin=child, env=env) as engine:
        child.close()
        client.settimeout(12)

        def state():
            length, = struct.unpack(">I", client.recv(4, socket.MSG_WAITALL))
            return json.loads(client.recv(length, socket.MSG_WAITALL))

        try:
            msg = json.dumps(dict(action=dict(op="session"), revision=0, paths=[])).encode()
            client.sendall(struct.pack(">I", len(msg)) + msg + bytes(1025))
            opened = state()
            assert opened["sessionPhase"] == "unlocked" and opened["ring"]["id"] == "temp"
            yield
            locked = state()
            assert locked["sessionPhase"] == "locked" and locked["lockAck"]
            assert not locked["ring"] and not locked["files"] and not locked["work"]["epoch"]
        finally:
            client.close()
            engine.wait(timeout=4)


def xdo(*args):
    subprocess.run(["xdotool", *args], check=True, timeout=4)


def window(title):
    for _ in range(56):
        found = subprocess.run(
            ["xdotool", "search", "--onlyvisible", "--name", title], capture_output=True, text=True
        )
        if found.returncode == 0:
            wid = found.stdout.splitlines()[0]
            xdo("windowfocus", wid)
            time.sleep(0.35)
            return wid
        time.sleep(0.1)
    raise RuntimeError("Missing window " + title)


def capture(name):
    screen = ImageGrab.grab(xdisplay=os.environ["DISPLAY"])
    screen.save("target/visual/gtk-resume-" + name + ".png")
    return screen


def draw():
    xdo("key", "space", "Right", "space", "Right", "space", "Right", "space",
        "Down", "space", "Left", "space", "Left", "space", "Left", "space", "Return")
    time.sleep(1.7)


def exercise():
    main = window("^Gen-Cypher Desktop$")
    time.sleep(2)
    title = "Gen-Cypher Desktop .*Schéma du profil"

    def click(x, y):
        xdo("mousemove", "--window", main, str(x), str(y), "click", "1")
        time.sleep(0.3)

    xdo("key", "ctrl+4")
    time.sleep(0.5)
    xdo("key", "Tab", "Return")
    window(title)
    draw()
    xdo("windowfocus", main, "key", "ctrl+2")
    time.sleep(0.6)
    capture("open")
    click(252, 386)
    window("Ouvrir avec reprise par schéma")
    xdo("type", password.decode())
    xdo("key", "Return")
    time.sleep(1.7)
    for step in ("reopen", "lock"):
        if step == "reopen" and "--idle" in sys.argv:
            if "--viewer" in sys.argv:
                xdo("windowfocus", main, "key", "ctrl+1")
                time.sleep(0.65)
                capture("before-viewer")
                click(424, 323)
                time.sleep(0.75)
                capture("selection")
                xdo("key", "ctrl+Return")
                window("Gen-Cypher Desktop .*Consultation")
                capture("covered")
                xdo("key", "ctrl+r")
                time.sleep(0.45)
                capture("disclosed")
            # Exercise the production deadline, without overriding its clock.
            until = time.monotonic() + 301
            for minute in range(1, 6):
                time.sleep(max(0, until - 301 + 60 * minute - time.monotonic()))
                print(f"Native inactivity test · {minute}/5 min", flush=True)
            time.sleep(max(0, until - time.monotonic()))
            if "--viewer" in sys.argv:
                assert subprocess.run(["xdotool", "search", "--onlyvisible", "--name", ".*Consultation"]).returncode == 1
        else:
            xdo("windowfocus", main, "key", "ctrl+3")
            time.sleep(0.6)
            # The confirmation reminder moves the action down after a resume.
            screen = capture("policy")
            rows = [y for y in range(370, 650) if screen.getpixel((108, y))[2] > 230
                    and screen.getpixel((300, y))[2] > 230]
            assert len(rows) >= 20, "The current keyring should allow suspension"
            click(213, rows[len(rows) // 2])
        time.sleep(0.65)
        capture("paused")
        xdo("windowfocus", main, "key", "Return")
        window(title)
        if step == "reopen":
            draw()
            capture("restored")
            # An export should ask for confirmation in place. Cancelling
            # must leave the ring restricted and never open the file picker.
            xdo("windowfocus", main, "key", "ctrl+2")
            time.sleep(0.65)
            capture("ring")
            click(954, 460)
            window("Confirmer le mot de passe")
            xdo("key", "Escape")
            time.sleep(0.4)
            xdo("windowfocus", main)
            click(954, 460)
            window("Confirmer le mot de passe")
            xdo("type", password.decode())
            xdo("key", "Return")
            window("Exporter les clés")
            xdo("key", "Escape")
            time.sleep(0.55)
        else:
            xdo("key", "ctrl+l")
            time.sleep(0.7)
            assert subprocess.run(["xdotool", "search", "--onlyvisible", "--name", title]).returncode == 1
            xdo("windowfocus", main, "key", "ctrl+4")
            time.sleep(0.5)
            xdo("key", "Tab", "Return")
            window(title)
            xdo("key", "Escape")
    xdo("windowfocus", main, "key", "ctrl+q")


with subprocess.Popen(
    ["gnome-keyring-daemon", "--foreground", "--unlock", "--components=secrets"],
    stdin=subprocess.PIPE, stdout=subprocess.DEVNULL,
) as service:
    try:
        service.stdin.write(b"only this disposable login fixture")
        service.stdin.close()
        time.sleep(0.7)
        create_fixture()
        with subprocess.Popen([binary], cwd=Path.home(), env=dict(os.environ, G_DEBUG="fatal-criticals")) as app:
            try:
                with silent_shell():
                    exercise()
                assert app.wait(timeout=6) == 0
            except BaseException:
                capture("failure")
                app.terminate()
                raise
    finally:
        service.terminate()
