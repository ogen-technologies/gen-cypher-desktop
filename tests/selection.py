"""Exercise the actual isolated GTK viewer and a second client on a disposable X11 server."""

import io
from concurrent.futures import ThreadPoolExecutor
from compat import session
import os
from pathlib import Path
import socket
import struct
import subprocess
import sys
import time
from contextlib import contextmanager

import cairo
import gi
from PIL import ImageGrab

assert Path.home().name.startswith("gen-cypher-desktop-display-")
assert os.environ["DISPLAY"].startswith(":") and os.environ["DISPLAY"] != ":0"
assert Path(os.environ["XAUTHORITY"]).parent.name.startswith("xvfb-run.")
gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import Gdk, GLib, Gtk  # noqa: E402

Gtk.init()
display = Gdk.Display.get_default()
clipboard = display.get_clipboard()
primary = display.get_primary_clipboard()
note = (
    "Bonjour à toute l’équipe,\n\n"
    "Voici le programme de notre prochain atelier.\n\n"
    "    09 h 30   Accueil et présentation des projets\n"
    "    10 h 00   Relecture des maquettes\n"
    "    11 h 30   Synthèse et prochaines étapes\n\n"
    "Le rendez-vous est fixé à la médiathèque, salle des cartes.\n"
    "Pensez à apporter vos carnets et vos croquis.\n\n"
    "À bientôt !\n"
)


def process(seconds=0.15):
    until = time.monotonic() + seconds
    while time.monotonic() < until:
        while GLib.MainContext.default().iteration(False):
            pass
        time.sleep(0.005)


def read(cb=clipboard):
    response = []

    def done(source, result):
        try:
            response.append(source.read_text_finish(result))
        except GLib.Error:
            response.append(None)

    cb.read_text_async(None, done)
    for _ in range(60):
        process(0.025)
        if response:
            return response[0]
    raise AssertionError("Clipboard read did not complete")


def interact(*args):
    subprocess.run(["xdotool", *args], check=True)
    process()


def shot(name):
    ImageGrab.grab(bbox=(0, 0, 960, 700), xdisplay=os.environ["DISPLAY"]).save(
        "target/visual/" + name + ".png"
    )


@contextmanager
def viewer(kind, payload, *, disconnect=False):
    parent, child = socket.socketpair()
    parent.settimeout(12)
    proc = subprocess.Popen([sys.argv[1], "--viewer"], stdin=child)
    child.close()
    try:
        parent.sendall(struct.pack(">BQ", kind, len(payload)))
        assert parent.recv(1) == b"\x01"
        parent.sendall(payload)
        wid = subprocess.check_output(
            [
                "xdotool",
                "search",
                "--sync",
                "--onlyvisible",
                "--name",
                "Gen-Cypher Desktop .*Consultation",
            ],
            timeout=10,
            text=True,
        ).splitlines()[0]
        interact("windowfocus", "--sync", wid)
        process(0.6)
        clipboard.set("previous")
        primary.set("private")
        process()
        yield wid
        if disconnect:
            parent.shutdown(socket.SHUT_RDWR)
        else:
            interact("key", "Escape")
        assert proc.wait(timeout=5) == 0
    except Exception:
        shot("selection-error")
        raise
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        parent.close()


def body():
    return ImageGrab.grab(bbox=(0, 115, 960, 330), xdisplay=os.environ["DISPLAY"]).tobytes()


with viewer(0, note.encode()) as wid:
    shot("viewer-masked")
    hidden = body()
    interact("key", "ctrl+f", "ctrl+a", "ctrl+c")
    assert read() == "previous" and read(primary) == "private"
    assert body() == hidden
    interact("key", "ctrl+shift+c")
    assert read() == note and read(primary) == "private"
    assert body() == hidden
    clipboard.set("previous")
    process()
    interact("key", "ctrl+r")
    assert body() != hidden
    interact("key", "ctrl+Home", *["shift+Right"] * 7)
    shot("selection-text")
    assert read(primary) == "private" and read() == "previous"
    # The explicit toolbar actions also work with the keyboard selection.
    interact("mousemove", "--window", wid, "683", "82", "click", "1")
    assert read() == "Bonjour"
    shot("copy-text")
    interact("mousemove", "--window", wid, "900", "666", "click", "1")
    assert read() is None
    interact("key", "ctrl+c")
    assert read() == "Bonjour"
    interact("key", "ctrl+a")
    assert read(primary) == "private" and read() == "Bonjour"
    interact("key", "ctrl+c")
    assert read() == note
    interact("key", "ctrl+Home", "Down", "Down", "Home", "shift+End")
    shot("viewer")
    interact("key", "ctrl+Home")
    clipboard.set("changed")
    process()
    interact("mousemove", "--window", wid, "784", "82", "click", "1")
    assert read() == note
    # The viewer must retire a copy it still owns without another interaction.
    process(30.3)
    assert read() is None
    interact("key", "ctrl+shift+c")
    assert read() == note
    interact("key", "ctrl+f")
    interact("type", "atelier")
    interact("key", "Return")
    assert read(primary) == "private" and read() == note
    clipboard.set("intermediate")
    process()
    interact("key", "ctrl+shift+c")
    assert read() == note
    clipboard.set("newer")
    process()
assert read() == "newer"

with viewer(0, note.encode()) as wid:
    assert body() == hidden
    interact("key", "Return")
    assert body() != hidden
    interact("key", "ctrl+c")
    assert read() == "previous"
    interact(
        "mousemove",
        "--window",
        wid,
        "30",
        "143",
        "mousedown",
        "1",
        "mousemove",
        "--window",
        wid,
        "99",
        "143",
        "sleep",
        "0.2",
        "mouseup",
        "1",
    )
    assert read(primary) == "private" and read() == "previous"
    interact("key", "ctrl+Insert")
    fragment = read()
    assert fragment and fragment.startswith("Bon") and note.startswith(fragment)
    interact("key", "ctrl+r")
    assert body() == hidden
    interact("key", "ctrl+shift+c")
    assert read() == note
# A normal close withdraws an offer still belonging to this viewer.
assert read() is None

with viewer(0, note.encode(), disconnect=True) as wid:
    interact("mousemove", "--window", wid, "544", "395", "click", "1")
    assert read() == note and body() == hidden
    interact("mousemove", "--window", wid, "409", "395", "click", "1")
    assert body() != hidden
    # Holding the hide shortcut across repeat events must not expose the text.
    interact("keydown", "ctrl", "keydown", "r")
    for step in range(10):
        process(0.13)
        assert body() == hidden, step
    interact("keyup", "r", "keyup", "ctrl")
    interact("key", "ctrl+r")
    assert body() != hidden
    interact("mousemove", "--window", wid, "602", "82", "click", "1")
    assert body() == hidden
    interact("key", "ctrl+r")
    assert body() != hidden
    # Switching windows masks the document. Refocusing cannot reveal it.
    other = Gtk.Window(title="Focus fixture")
    other.present()
    process()
    interact("search", "--onlyvisible", "--name", "^Focus fixture$", "windowfocus", "--sync")
    other.destroy()
    process()
    interact("windowfocus", "--sync", wid)
    assert body() == hidden and read() == note
# Revocation over the private channel must also run normal GTK cleanup.
assert read() is None

# Poppler renders two selectable pages from a synthetic in-memory PDF.
data = io.BytesIO()
surface = cairo.PDFSurface(data, 500, 530)
ctx = cairo.Context(surface)
for line in ["Premiere page", "Deuxieme page"]:
    ctx.set_font_size(22)
    ctx.move_to(40, 70)
    ctx.show_text(line)
    ctx.show_page()
surface.finish()
with viewer(2, data.getvalue()) as wid:
    assert body() == hidden
    interact("key", "ctrl+shift+c")
    process(0.3)
    assert (read() or "").split() == ["Premiere", "page", "Deuxieme", "page"]
    assert body() == hidden
    clipboard.set("previous")
    process()
    interact("key", "ctrl+r")
    assert body() != hidden
    interact(
        "mousemove",
        "--window",
        wid,
        "255",
        "150",
        "mousedown",
        "1",
        "mousemove",
        "--window",
        wid,
        "464",
        "181",
        "sleep",
        "0.2",
        "mouseup",
        "1",
    )
    shot("selection-pdf")
    assert read(primary) == "private" and read() == "previous"
    interact("key", "ctrl+c")
    assert (read() or "").strip() == "Premiere page"
    interact("key", "ctrl+shift+c")
    process(0.3)
    assert (read() or "").split() == ["Premiere", "page", "Deuxieme", "page"]
    assert read(primary) == "private"
    interact("key", "ctrl+l")
    assert read() is None
assert read() is None
print(
    "Native selection, PRIMARY isolation, both PDF pages, copy-all and clipboard ownership verified"
)


def direct(run, state, file, keys=("Tab", "Return"), replace=None):
    """Drive the real engine and its single-use GTK clipboard owner."""
    args = {"id": file["id"], "epoch": state["work"]["epoch"], "error": replace is not None}
    assert file["copyable"]
    with ThreadPoolExecutor(1) as pool:
        future = pool.submit(run, "copyText", **args)
        try:
            wid = subprocess.check_output(
                [
                    "xdotool",
                    "search",
                    "--sync",
                    "--onlyvisible",
                    "--name",
                    "Gen-Cypher Desktop .*Copier le texte",
                ],
                timeout=6,
                text=True,
            ).splitlines()[0]
            interact("windowfocus", "--sync", wid)
            assert (
                subprocess.run(
                    ["xdotool", "search", "--onlyvisible", "--name", "Consultation temporaire"]
                ).returncode
                == 1
            )
            if replace is not None:
                replace.write_text("changed after verification")
            interact("key", *keys)
            result = future.result(timeout=4)
            assert note[:10] not in str(result) and read(primary) == "private"
            return result
        except Exception:
            shot("direct-error")
            interact("key", "Escape")
            if future.done():
                print(future.result().get("message"))
            raise


home = Path.home()
plain = home / "note.txt"
plain.write_text(note)
report = home / "two.pdf"
report.write_bytes(data.getvalue())
invalid = home / "binary.txt"
invalid.write_bytes(b"abc\0rest")
image = home / "photo.png"
image.write_bytes(b"bitmap")
with session(home, sys.argv[1], 1) as run:
    run("generate", name="Text", keyBytes=32)
    state = run("add", [plain, report, invalid, image])
    f, pdf, binary, pic = state["files"]
    assert not pic["copyable"]
    context = {"epoch": state["work"]["epoch"]}
    clipboard.set("previous")
    primary.set("private")
    process()
    for rejected in [binary, pic]:
        assert run("copyText", id=rejected["id"], error=True, **context)["clipboardMs"] == 0
    assert direct(run, state, f, ("Escape",))["clipboardMs"] == 0 and read() == "previous"
    offer = direct(run, state, f)
    assert 0 < offer["clipboardMs"] <= 30000
    assert read() == note
    # Another application replacing our offer retains it even on explicit revocation.
    clipboard.set("other")
    process(1.2)
    events = []
    run("clearClipboard", events=events)
    assert events == [{"kind": "clipboardCleared", "revision": offer["revision"]}]
    assert read() == "other"
    assert direct(run, state, pdf)["clipboardMs"] > 0
    assert read().split() == ["Premiere", "page", "Deuxieme", "page"]
    assert run("clearClipboard")["clipboardMs"] == 0 and read() is None
    plan = run("prepareBatch", mode="copy", ids=[f["id"]], **context)["batch"]
    run("executeBatch", [home], id=plan["token"])
    run("clear")
    protected = home / "note.txt.gcypher"
    state = run("add", [protected])
    doc = state["files"][0]
    before = set(home.iterdir())
    copied = direct(run, state, doc)
    assert copied["work"]["matches"][doc["id"]]["complete"] and read() == note
    assert set(home.iterdir()) == before
    tampered = home / "broken.txt.gcypher"
    content = bytearray(protected.read_bytes())
    content[-1] ^= 1
    tampered.write_bytes(content)
    bad = run("add", [tampered])["files"][-1]
    assert run("copyText", id=bad["id"], error=True, **context)["clipboardMs"] > 0
    assert read() == note
    assert run("closeRing", **context)["clipboardMs"] == 0 and read() is None
    run("copyText", id=doc["id"], epoch="", error=True)
    state = run("add", [plain])
    file = state["files"][-1]
    clipboard.set("preserved")
    process()
    changed = direct(run, state, file, replace=plain)
    assert changed["clipboardMs"] == 0 and read() == "preserved"
    run("clear")
    state = run("add", [plain])
    lock = direct(run, state, state["files"][0], ("ctrl+l",))
    assert lock["lockAck"] and not lock["ring"] and not lock["files"] and read() == "preserved"
    # Undo the prior replacement fixture before testing an unrelated exit.
    plain.write_text(note)
    state = run("add", [plain])
    assert direct(run, state, state["files"][0])["clipboardMs"] > 0
    assert read() == note
# Closing the desktop connection without a lock request must revoke the owner.
assert read() is None
print(
    "Direct text / PDF copy, encrypted contents, cancellation, ownership, change and lock verified"
)
