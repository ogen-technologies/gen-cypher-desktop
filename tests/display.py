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
from contextlib import contextmanager
from pathlib import Path

from PIL import Image, ImageGrab

assert os.environ["DISPLAY"] != ":0" and "gen-cypher-desktop-display-" in os.environ["HOME"]


def screenshot(name, bounds=None):
    if bounds is None and name in {"gtk", "gtk-create", "gtk-keys", "gtk-initialized"}:
        bounds = (0, 0, 1160, 780)
    frame = ImageGrab.grab(bbox=bounds, xdisplay=os.environ["DISPLAY"])
    # The guide directory may be shared by parallel test runs. Publish a
    # complete PNG and keep test assertions local to this display.
    target = Path("target/visual") / (name + ".png")
    with tempfile.NamedTemporaryFile(dir=target.parent, delete=False) as out:
        temp = Path(out.name)
        try:
            frame.save(out, format="PNG")
            out.flush()
            temp.replace(target)
        finally:
            temp.unlink(missing_ok=True)
    return frame


def profile_area(stage):
    frame = screenshot("gtk-profile-" + stage)
    return frame.crop((72, 179, 214, 246)).tobytes()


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


def assert_launcher_identity(wid):
    # Check the instance as well as the name hint consumed by desktop shells.
    launcher = Path("scripts/com.ogen.GenCypherDesktop.desktop")
    wm_class = subprocess.check_output(["xprop", "-id", wid, "WM_CLASS"], text=True).strip()
    assert f'"{launcher.stem}"' in wm_class, wm_class
    print(wm_class, flush=True)


def interact(*args):
    subprocess.run(["xdotool", *args], check=True)


def window_bounds(window):
    geometry = subprocess.check_output(
        ["xdotool", "getwindowgeometry", "--shell", window], text=True
    )
    bounds = dict(line.split("=", 1) for line in geometry.splitlines())
    return tuple(int(bounds[k]) for k in ("X", "Y", "WIDTH", "HEIGHT"))


def pattern_grid(window):
    # Locate the actual, initially empty grid. Fonts, window decorations and
    # the compact layout can all move it. Only this fixture's fake pattern is used.
    x, y, w, h = window_bounds(window)

    def capture():
        return ImageGrab.grab(bbox=(x, y, x + w, y + h), xdisplay=os.environ["DISPLAY"])

    def centers(coords):
        bands = []
        for i in coords:
            if not bands or bands[-1][-1] + 1 != i:
                bands.append([])
            bands[-1].append(i)
        return [band[len(band) // 2] for band in bands if len(band) >= 4]

    image = capture()
    idle, active = (141, 169, 204), (123, 197, 255)
    rows = centers(
        j for j in range(h) if sum(image.getpixel((i, j))[:3] == idle for i in range(w)) >= 16
    )
    assert len(rows) == 4, rows
    columns = centers(i for i in range(w) if image.getpixel((i, rows[0]))[:3] == idle)
    assert len(columns) == 4, columns

    def expect_points(count, timeout=1.5):
        deadline = time.monotonic() + timeout
        while True:
            frame = capture()
            colors = [frame.getpixel((i, j))[:3] for j in rows for i in columns]
            if colors.count(active) == count and colors.count(idle) == 16 - count:
                return
            assert time.monotonic() < deadline, "Unexpected native pattern visibility"
            time.sleep(0.1)

    return columns, rows, expect_points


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


@contextmanager
def pinned_child(parent, role):
    """Observe only a direct child of our disposable process, even on PID reuse."""
    suffix = b"\0--" + role.encode() + b"\0"
    children = Path(f"/proc/{parent.pid}/task/{parent.pid}/children").read_text().split()
    for pid in children:
        proc = Path("/proc") / pid
        try:
            if not (proc / "cmdline").read_bytes().endswith(suffix):
                continue
            handle = os.pidfd_open(int(pid))
        except FileNotFoundError:
            continue
        try:
            assert f"PPid:\t{parent.pid}\n" in (proc / "status").read_text()
            assert (proc / "cmdline").read_bytes().endswith(suffix)
            terminated = select.poll()
            terminated.register(handle, select.POLLIN)
            yield handle, terminated
        finally:
            os.close(handle)
        return
    raise AssertionError(f"Missing test child {role}")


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


# A private, deliberately unreadable TPM catalog needs no real TPM. The only
# confirmation input is the public code displayed by the native window.
def check_locked_removal():
    global app
    temp = Path(os.environ["XDG_DATA_HOME"]) / "removal"
    data = temp / "gen-cypher-desktop"
    data.mkdir(mode=0o700, parents=True)
    target = data / ("abc12345def0" + "f" * 20 + ".kdb")
    original = b"synthetic unreadable keyring"
    target.write_bytes(original)
    target.chmod(0o600)
    app = subprocess.Popen(
        [sys.argv[2]], cwd=Path.home(), env={**os.environ, "XDG_DATA_HOME": str(temp)}
    )
    try:
        wid = find_window("^Gen-Cypher Desktop$")
        time.sleep(2.4)
        for action in ("cancel", "lock", "confirm"):
            interact("windowfocus", wid, "key", "ctrl+2")
            time.sleep(0.55)
            interact("mousemove", "--window", wid, "984", "304", "click", "1")
            confirm = find_window("Supprimer le trousseau TPM")
            interact("windowfocus", confirm)
            time.sleep(0.4)
            if action == "cancel":
                screenshot("gtk-ring-removal")
                interact("type", "ABC1 2345 DEF1")
                interact("key", "Tab", "Return")
            else:
                interact("type", "abc1 2345 def0")
                time.sleep(0.2)
                if action == "lock":
                    interact("key", "ctrl+l")
                else:
                    interact("key", "Tab", "Tab", "Return")
            time.sleep(0.85)
            if action != "confirm":
                assert target.read_bytes() == original
        assert not target.exists(), (
            "Native deletion required the exact code and explicit acceptance"
        )
        interact("windowfocus", wid, "key", "ctrl+q")
        assert app.wait(timeout=5) == 0
    finally:
        if app.poll() is None:
            app.terminate()
            app.wait(timeout=5)


check_locked_removal()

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
    assert_launcher_identity(wid)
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
        ["xdotool", "windowfocus", wid, "mousemove", "898", "270", "click", "1"], check=True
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
    screenshot("gtk-chooser")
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
    # A row action takes a separate native route even without a batch destination.
    interact("windowfocus", wid, "mousemove", "--window", wid, "722", "386", "click", "1")
    direct = find_window("Copier le texte")
    interact("windowfocus", "--sync", direct)
    # Only the native confirmation for this synthetic document belongs in the guide.
    time.sleep(0.25)
    x, y, w, h = window_bounds(direct)
    screenshot("copy-confirm", bounds=(x, y, x + w, y + h))
    interact("key", "Escape")
    time.sleep(0.5)
    assert os.path.exists(original) and not os.path.exists(original + ".gcypher")
    interact("windowfocus", wid, "mousemove", "--window", wid, "966", "179", "click", "1")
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
    # Exercise both native branches. The final .kring path also has to be
    # recognized when GTK accepted a name without its suffix.
    previous = Path(ui_export).read_bytes()
    for cancel in (True, False):
        interact("windowfocus", wid, "mousemove", "--window", wid, "966", "179", "click", "1")
        export = find_window("Exporter les cl")
        time.sleep(0.5)
        interact("windowfocus", "--sync", export, "key", "ctrl+a")
        interact("type", ui_export.removesuffix(".kring") if cancel else ui_export)
        time.sleep(0.35)
        interact("key", "Return")
        time.sleep(0.7)
        # GTK can complete the suffix before Enter in either branch.
        # Only accept its overwrite prompt on this disposable display, never
        # confirm the application's password dialog as a side effect.
        if subprocess.run(
            ["xdotool", "search", "--onlyvisible", "--name", "Mettre à jour la sauvegarde"],
            stdout=subprocess.DEVNULL,
        ).returncode:
            screenshot("gtk-existing-name")
            interact("key", "alt+r")
        update = find_window("Mettre à jour la sauvegarde")
        interact("windowfocus", "--sync", update)
        time.sleep(0.3)
        screenshot("gtk-update-bundle")
        if cancel:
            interact("key", "Escape")
            time.sleep(0.6)
            assert Path(ui_export).read_bytes() == previous
        else:
            interact("type", "testphrase123456")
            interact("key", "Return")
            for _ in range(90):
                if Path(ui_export).read_bytes() != previous:
                    break
                time.sleep(0.1)
            assert Path(ui_export).read_bytes() != previous
            time.sleep(1)
    screenshot("gtk-before-replace")
    interact("windowfocus", wid, "mousemove", "--window", wid, "865", "636", "click", "1")
    time.sleep(0.4)
    screenshot("gtk-chosen")
    interact("windowfocus", wid, "key", "ctrl+Return")
    confirmed = find_window("Remplacer les originaux")
    time.sleep(0.3)
    screenshot("gtk-confirm")
    interact("windowfocus", confirmed, "key", "Return")
    time.sleep(0.4)
    assert os.path.exists(original) and not os.path.exists(original + ".gcypher")
    # A priority lock must unwind the nested GTK confirmation and the picker.
    interact("windowfocus", wid, "mousemove", "--window", wid, "865", "636", "click", "1")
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
    # Open via the title bar once. Subsequent reopenings exercise Ctrl+4.
    interact("windowfocus", wid, "mousemove", "--window", wid, "771", "37", "click", "1")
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
    _, _, expect_points = pattern_grid(pattern)
    interact("windowfocus", pattern, "key", *sequence[:-1])
    expect_points(8)
    interact("key", "BackSpace")
    expect_points(7)
    interact("key", "space", "Return")
    time.sleep(0.3)
    interact("key", *sequence)
    time.sleep(1.7)
    created_area = profile_area("created")
    assert len(list((Path(os.environ["XDG_DATA_HOME"]) / "gen-cypher-desktop").glob("*.kpf"))) == 1
    interact("windowfocus", wid, "key", "ctrl+l")
    time.sleep(0.8)
    interact("key", "ctrl+4")
    time.sleep(0.5)
    locked_area = profile_area("locked")
    interact("windowfocus", wid, "key", "Tab", "Return")
    pattern = find_window("Gen-Cypher Desktop .*Schéma du profil")
    interact("windowfocus", pattern)
    time.sleep(0.4)
    columns, rows, expect_points = pattern_grid(pattern)
    for y, row in [(rows[0], columns), (rows[1], reversed(columns))]:
        for x in row:
            interact("mousemove", "--window", pattern, str(x), str(y), "click", "1")
    # Lifting the pointer must no longer hide the trace on every click.
    expect_points(8)
    interact("key", "ctrl+h")
    expect_points(0)
    interact("key", "ctrl+h")
    expect_points(8)
    interact("key", "Return")
    time.sleep(1.3)
    reopened_area = profile_area("reopened")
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
        columns, rows, expect_points = pattern_grid(pattern)
        if cancel:
            interact("key", "space")
            expect_points(1)
            interact("key", "ctrl+l")
        else:
            left, right = columns[0], columns[-1]
            interact("mousemove", "--window", pattern, str(left), str(rows[0]), "mousedown", "1")
            for x, y in [(right, rows[0]), (right, rows[1]), (left, rows[1])]:
                time.sleep(0.12)
                interact("mousemove", "--window", pattern, str(x), str(y))
            interact("mouseup", "1")
            expect_points(8)
            # The idle timer hides the drawing, without invalidating the input.
            expect_points(0, timeout=12)
            interact("key", "ctrl+h")
            expect_points(8)
            interact("key", "ctrl+h")
            expect_points(0)
            interact("key", "Return")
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
    drag_area = profile_area("drag")

    # Ignore window chrome and the pointer. Neither the lock transition nor
    # the subsequent unlock can be proven with another run's screenshots.
    assert created_area != locked_area
    assert created_area == reopened_area == drag_area
    # Exercise WebKit pointer capture in the actual GTK workspace. Only synthetic
    # documents in the isolated home are selected, never files from the desktop.
    store = Path(os.environ["XDG_DATA_HOME"]) / "gen-cypher-desktop"
    catalog = next(store.glob("*.kpf"))
    original_catalog = catalog.read_bytes()
    interact("windowfocus", wid, "mousemove", "--window", wid, "230", "311", "click", "1")
    time.sleep(0.35)
    interact("type", "Work")
    interact("key", "Return")
    time.sleep(0.7)
    assert catalog.read_bytes() != original_catalog, "Creating a group did not update the profile"
    empty_catalog = catalog.read_bytes()

    def choose_only_document(title):
        # The fixture directory contains one matching file for each chooser.
        picker = find_window(title)
        time.sleep(0.65)
        interact(
            "windowfocus",
            "--sync",
            picker,
            "mousemove",
            "--window",
            picker,
            "242",
            "91",
            "click",
            "--repeat",
            "2",
            "--delay",
            "100",
            "1",
        )
        time.sleep(0.95)

    interact("windowfocus", wid, "key", "ctrl+o")
    choose_only_document("Ajouter des fichiers")
    screenshot("gtk-group-start")
    interact("windowfocus", wid, "mousemove", "--window", wid, "422", "323", "mousedown", "1")
    for x, y in [(380, 350), (270, 400), (152, 403)]:
        interact("mousemove", "--window", wid, str(x), str(y))
        time.sleep(0.18)
    screenshot("gtk-group-drop")
    interact("mouseup", "1")
    time.sleep(0.8)
    screenshot("gtk-saved")
    assert catalog.read_bytes() != empty_catalog, "The pointer drop did not persist the selection"
    assert Path(original).read_bytes() == b"unchanged"

    interact("mousemove", "--window", wid, "134", "668", "click", "1")
    time.sleep(0.45)
    screenshot("gtk-export-review")
    interact("key", "Tab", "Tab", "Return")
    export_dialog = find_window("Exporter le profil")
    time.sleep(0.4)
    profile_backup = Path(fixture) / "sample.kprofile"
    interact("windowfocus", "--sync", export_dialog, "key", "ctrl+a")
    interact("type", str(profile_backup))
    time.sleep(0.3)
    interact("key", "Return")
    export_grid = find_window("Gen-Cypher Desktop .*Schéma de sauvegarde")
    interact("windowfocus", export_grid)
    time.sleep(0.35)
    screenshot("gtk-profile-export")
    export_sequence = ["Down", "Down", *sequence]
    interact("key", *export_sequence)
    time.sleep(0.3)
    interact("key", *export_sequence)
    for _ in range(90):
        if profile_backup.is_file():
            break
        time.sleep(0.1)
    assert profile_backup.read_bytes()[:8] == b"KRYPBK02"
    time.sleep(1.0)
    interact("windowfocus", wid, "key", "ctrl+l")
    time.sleep(0.8)
    interact("key", "ctrl+4")
    time.sleep(0.4)
    interact("key", "Tab", "Tab", "Return")
    choose_only_document("Restaurer le profil")
    import_grid = find_window("Gen-Cypher Desktop .*Ouvrir la sauvegarde")
    interact("windowfocus", import_grid)
    time.sleep(0.3)
    screenshot("gtk-profile-import")
    interact("key", *export_sequence)
    local_grid = find_window("Gen-Cypher Desktop .*Nouveau schéma local")
    interact("windowfocus", local_grid)
    time.sleep(0.3)
    interact("key", *sequence)
    time.sleep(0.3)
    interact("key", *sequence)
    for _ in range(90):
        if len(list(store.glob("*.kpf"))) == 2:
            break
        time.sleep(0.1)
    time.sleep(0.65)
    screenshot("gtk-profile-restored")
    assert len(list(store.glob("*.kpf"))) == 2
    # Exercise the native decision. Both profiles have synthetic data.
    catalogs = sorted(store.glob("*.kpf"))
    original_snapshots = {path: path.read_bytes() for path in catalogs}
    interact("windowfocus", wid, "key", "ctrl+l")
    time.sleep(0.9)
    for decision in ("cancel", "lock", "confirm"):
        interact("windowfocus", wid, "key", "ctrl+4")
        time.sleep(0.4)
        # Close, two profiles, restore, create, manage.
        interact("key", *(["Tab"] * 5), "Return")
        time.sleep(0.45)
        if decision == "confirm":
            # Remove only the restored profile, keeping the original for restart.
            index = 1 - catalogs.index(catalog)
            interact("key", *(["Tab"] * (index + 1)), "space", *(["Tab"] * (3 - index)), "Return")
            confirm_window = find_window("Supprimer le profil verrouillé")
            interact("windowfocus", confirm_window, "key", "Tab", "Return")
        else:
            interact("key", "space", "Tab", "Tab", "Tab", "Tab", "Return")
            confirm_window = find_window("Supprimer 2 profils verrouillés")
            interact("windowfocus", confirm_window)
            time.sleep(0.35)
            screenshot("gtk-profile-removal")
            interact("key", "Return" if decision == "cancel" else "ctrl+l")
        time.sleep(1.0)
        if decision != "confirm":
            assert {p: p.read_bytes() for p in store.glob("*.kpf")} == original_snapshots
    assert list(store.glob("*.kpf")) == [catalog]
    assert catalog.read_bytes() == original_snapshots[catalog]
    assert profile_backup.is_file() and Path(original).read_bytes() == b"unchanged"
    interact("windowfocus", wid, "key", "ctrl+4")
    time.sleep(0.45)
    interact("key", "Tab", "Return")
    reopened = find_window("Gen-Cypher Desktop .*Schéma du profil")
    interact("windowfocus", reopened, "key", *sequence)
    time.sleep(1.6)
    # Freeze only the engine of this disposable desktop, with an open profile.
    # Pin its identity before sending any signal. Lock must time out, close
    # the engine and revoke network evidence even if it cannot reply.
    with pinned_child(app, "engine") as (handle, terminated):
        signal.pidfd_send_signal(handle, signal.SIGSTOP)
        interact("windowfocus", wid, "key", "ctrl+l")
        assert terminated.poll(16000), "Lock failed to stop an unresponsive engine"
        # Let the asynchronous WebKit message replace the locked workspace.
        time.sleep(0.4)
        wait_for_signal((255, 140, 145), "gtk-timeout")
    interact("windowfocus", wid)
    interact("key", "ctrl+q")
    assert app.wait(timeout=5) == 0
finally:
    if app.poll() is None:
        app.terminate()
    app.wait(timeout=4)


# Restart with the saved test profile. The GTK modal runs a nested main loop
# while normal polling of the engine is suspended.
for failure in ("engine", "terminate", "desktop"):
    app = subprocess.Popen([sys.argv[1]], cwd=fixture)
    try:
        wid = find_window("^Gen-Cypher Desktop$")
        wait_for_signal((126, 230, 186), "gtk-restart")
        interact("windowfocus", wid, "key", "ctrl+4")
        time.sleep(0.5)
        interact("key", "Tab", "Return")
        title = "Gen-Cypher Desktop .*Schéma du profil"
        modal = find_window(title)
        interact("windowfocus", modal, "key", "space", "Right", "space")
        with pinned_child(app, "engine") as (handle, terminated):
            if failure == "engine":
                signal.pidfd_send_signal(handle, signal.SIGKILL)
                wait_for_signal((255, 140, 145), "gtk-modal-failure")
                assert subprocess.run(
                    ["xdotool", "search", "--onlyvisible", "--name", title]
                ).returncode == 1
                interact("windowfocus", wid, "key", "ctrl+q")
            elif failure == "terminate":
                app.terminate()
            else:
                # The desktop cannot run any cleanup after SIGKILL.
                app.kill()
            assert app.wait(timeout=5) == (-signal.SIGKILL if failure == "desktop" else 0)
            assert terminated.poll(3000), "Orphaned engine after desktop exit"
        with (store / ".lock").open("rb") as lockfile:
            fcntl.flock(lockfile, fcntl.LOCK_EX | fcntl.LOCK_NB)
        assert catalog.read_bytes() == original_snapshots[catalog]
    finally:
        if app.poll() is None:
            app.kill()
        app.wait(timeout=5)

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
        "6",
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
        if ".txt." in f["name"]:
            assert_launcher_identity(wid)
        time.sleep(0.8)
        screenshot("masked-" + f["name"].split(".")[-2])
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
            assert not (b > 200 and r < 20 and g < 20), "Media visible before disclosure"
        subprocess.run(["xdotool", "windowfocus", "--sync", wid, "key", "ctrl+r"], check=True)
        time.sleep(0.8)
        screenshot("view-" + f["name"].split(".")[-2])
        if ".webm." in f["name"]:
            r, g, b = ImageGrab.grab(xdisplay=os.environ["DISPLAY"]).getpixel((480, 360))[:3]
            assert b > 200 and r < 20 and g < 20, "Missing decoded video frame"
            for revealed in (False, True):
                subprocess.run(["xdotool", "key", "ctrl+r"], check=True)
                time.sleep(0.65)
                r, g, b = ImageGrab.grab(xdisplay=os.environ["DISPLAY"]).getpixel((480, 360))[:3]
                assert (b > 200 and r < 20 and g < 20) == revealed, "Unexpected video disclosure"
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
    saved_profiles = state()["profiles"]
    assert saved_profiles == [catalog.stem]
    profile = catalog.stem
    send("profileOpen", id=profile, password=bytes([1, 2, 3, 4, 8, 7, 6, 5]))
    previous = state()["profile"]
    assert previous["name"] == "Family"
    assert previous["files"][0]["name"] == "original.txt"
    assert previous["groups"][0]["name"] == "Work"
    assert previous["files"][0]["group"] == previous["groups"][0]["id"]
    send("librarySave", name="Tests", profile=profile, ids=[f["id"] for f in files])
    stored = state()["profile"]
    assert stored["groups"][1]["name"] == "Tests" and len(stored["files"]) == 9
    batch("preview", [stored["files"][1]["id"]], profile=profile)
    wid = find_window("Gen-Cypher Desktop .*Consultation")
    subprocess.run(
        ["xdotool", "windowfocus", "--sync", wid, "sleep", "0.2", "key", "ctrl+l"], check=True
    )
    locked = state()
    assert locked["profile"] is None
    assert locked["ring"] is None and not locked["files"] and not locked["key"]
    # An idle pause must revoke a live viewer before the profile can resume.
    send("profileOpen", id=profile, password=bytes([1, 2, 3, 4, 8, 7, 6, 5]))
    state()
    send("newDesktop", password=password, name="Resume fixture")
    ring_id = state()["ring"]["id"]
    send("import", [portable], password)
    epoch = state()["work"]["epoch"]
    send("authorizeResume", password=password, profile=profile, epoch=epoch, id=ring_id, desktop=True)
    enabled = state()
    assert enabled["resumeReady"]
    doc = next(entry for entry in enabled["profile"]["files"] if entry["name"] == "note.txt.gcypher")
    batch("preview", [doc["id"]], profile=profile)
    wid = find_window("Gen-Cypher Desktop .*Consultation")
    with pinned_child(engine, "viewer") as (_, terminated):
        subprocess.run(["xdotool", "windowfocus", "--sync", wid, "sleep", "0.3", "key", "ctrl+r"], check=True)
        last = int(time.clock_gettime(time.CLOCK_BOOTTIME)) - 300
        pause = b"suspend:" + struct.pack(">Q", last)
        parent.sendall(struct.pack(">I", len(pause)) + pause)
        paused = state()
        if not paused.get("lockAck"):
            paused = state()
        assert paused["sessionPhase"] == "suspended" and paused["lockAck"]
        assert not paused["profile"] and not paused["ring"] and not paused["clipboardMs"]
        assert terminated.poll(0), "Viewer still running when the engine confirmed suspension"
    send("resume", password=bytes([1, 2, 3, 4, 8, 7, 6, 5]))
    resumed = state()
    assert resumed["ring"]["id"] == ring_id and resumed["ring"]["confirmationRequired"]
    assert resumed["profile"]["id"] == profile and resumed["resumeReady"]
    parent.sendall(struct.pack(">I", 4) + b"lock")
    assert state()["sessionPhase"] == "locked"
    # A crash while a protected document is visible cannot leave a renderer.
    send("session")
    state()
    send("import", [portable], password)
    state()
    send("add", [here / "note.txt.gcypher"])
    batch("preview", [state()["files"][0]["id"]])
    wid = find_window("Gen-Cypher Desktop .*Consultation")
    subprocess.run(["xdotool", "windowfocus", "--sync", wid, "sleep", "0.3", "key", "ctrl+r"], check=True)
    with pinned_child(engine, "viewer") as (_, terminated):
        engine.kill()
        assert engine.wait(timeout=5) == -signal.SIGKILL
        assert terminated.poll(3000), "Orphaned viewer after engine exit"
finally:
    service.terminate()
    service.wait(timeout=5)
    parent.close()
    engine.wait(timeout=5)

subprocess.run([sys.executable, "-B", "tests/window.py", sys.argv[2]], check=True, timeout=30)
