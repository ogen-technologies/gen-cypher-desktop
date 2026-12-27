"""Exercise the actual session service in a disposable, isolated D-Bus environment."""

import json
import os
from pathlib import Path
import socket
import struct
import subprocess
import sys
import time

base = Path.home()
assert (
    base.name.startswith("gen-cypher-desktop-profiles-")
    and Path(os.environ["XDG_DATA_HOME"]) == base / "data"
)
assert os.environ["DBUS_SESSION_BUS_ADDRESS"]
upgrade = sys.argv[-1] != sys.argv[1]
data = base / "data" / ("krypted" if upgrade else "gen-cypher-desktop")
sample = base / "rapport privé.txt"
sample.write_text("test")
other = base / "plan.pdf"
other.write_text("second")
backup = base / "groups.kprofile"
pwd = b"Gen-Cypher Desktop test only"
a = bytes([1, 4, 8, 7, 6, 9, 10, 14])
b = bytes([3, 5, 6, 8, 1, 7, 4, 2, 11])
service = subprocess.Popen(
    ["gnome-keyring-daemon", "--foreground", "--unlock", "--components=secrets"],
    stdin=subprocess.PIPE,
    stdout=subprocess.DEVNULL,
)
service.stdin.write(b"only this disposable login fixture")
service.stdin.close()
time.sleep(0.7)


def launch(binary=sys.argv[1]):
    conn, child = socket.socketpair()
    conn.settimeout(20)
    proc = subprocess.Popen([binary, "--engine"], stdin=child)
    child.close()
    return proc, conn


def run(op, pw=b"", extra=b"", paths=(), error=False, **args):
    msg = (
        b"lock"
        if op == "lock"
        else json.dumps({"action": {"op": op, **args}, "paths": list(map(str, paths))}).encode()
    )
    client.sendall(
        struct.pack(">I", len(msg))
        + msg
        + (pw.ljust(1025, b"\0") if op != "lock" else b"")
        + (extra.ljust(1025, b"\0") if extra else b"")
    )
    while True:
        (size,) = struct.unpack(">I", client.recv(4, socket.MSG_WAITALL))
        body = client.recv(size, socket.MSG_WAITALL)
        assert str(base).encode() not in body
        result = json.loads(body)
        assert result["kind"] != "fatal", result
        if result["kind"] == "state":
            assert result["error"] == error, (op, result)
            return result


engine, client = launch(sys.argv[-1])
try:
    state = run("newDesktop", pwd, name="Clés Linux")
    assert state["ring"]["desktop"]
    ring = state["ring"]["id"]
    key = run("generate", name="Dossier", keyBytes=32)["key"]
    run("profileNew", a[:5], name="invalide", error=True)
    state = run("profileNew", a, name="Confidentiel")
    p = state["profile"]["id"]
    group = run("groupNew", profile=p, name="Contrats")["profile"]["groups"][0]["id"]
    selected = run("add", paths=[sample, other])["files"]
    ids = [f["id"] for f in selected]
    entries = run("librarySave", profile=p, id=group, ids=ids)["profile"]["files"]
    assert len(entries) == 2 and all(e["group"] == group for e in entries)
    run("libraryMove", profile=p, ids=[entries[1]["id"]])
    run("profileBackup", pwd, paths=[backup], profile=p)
    local = data / (p + ".kpf")
    for path in [local, backup, data / (ring + ".kds")]:
        assert path.stat().st_mode & 0o077 == 0
        body = path.read_bytes()
        for private in [
            pwd,
            a,
            b"Contrats",
            b"Confidentiel",
            str(sample).encode(),
            sample.name.encode(),
        ]:
            assert private not in body
    state = run("lock")
    assert not state["profile"] and not state["ring"] and not state["files"]
    assert "Confidentiel" not in json.dumps(state)
    client.close()
    assert engine.wait(timeout=5) == 0
    engine, client = launch()
    run("openDesktop", b"wrong password", id=ring, error=True)
    assert run("openDesktop", pwd, id=ring)["key"] == key
    if upgrade:
        assert not (base / "data" / "gen-cypher-desktop").exists()
    assert run("profileOpen", b, id=p, error=True)["profile"] is None
    opened = run("profileOpen", a, id=p)["profile"]
    assert opened["files"][1]["group"] == ""
    run("profilePattern", a, b, profile=p)
    run("lock")
    run("profileOpen", a, id=p, error=True)
    run("profileOpen", b, id=p)
    sample.write_text("different content")
    assert not run("libraryLoad", profile=p, ids=[entries[0]["id"]], error=True)["files"]
    run("libraryLink", profile=p, id=entries[0]["id"], paths=[sample])
    assert len(run("libraryLoad", profile=p, ids=[entries[0]["id"]])["files"]) == 1
    run("openDesktop", pwd, id=ring)
    updated = run("replace")["profile"]["files"][0]
    assert (
        updated["encrypted"] and updated["name"].endswith(".gcypher") and updated["group"] == group
    )
    run("lock")
    q = run("profileNew", b, name="Second")["profile"]["id"]
    run("groupNew", profile=p, name="Interdit", error=True)
    run("libraryLoad", profile=q, ids=[updated["id"]], error=True)
    assert run("init")["profile"]["files"] == []
    added = run("libraryAdd", profile=q, paths=[other])["profile"]["files"]
    assert len(added) == 1 and added[0]["name"] == other.name
    second_path = data / (q + ".kpf")
    second_bytes = second_path.read_bytes()
    run("profileRemove", a, profile=q, error=True)
    deleted = run("profileRemove", b, profile=q)
    assert deleted["profile"] is None and q not in deleted["profiles"] and other.is_file()
    assert "secret Linux" not in deleted["message"]
    # Replacing a deleted catalog on disk cannot recreate its retired factor.
    second_path.write_bytes(second_bytes)
    second_path.chmod(0o600)
    missing = run("profileOpen", b, id=q, error=True)
    assert missing["profile"] is None and "Secret Service" in missing["message"]
    second_path.unlink()
    run("lock")
    run("profileImport", b"wrong password", a, paths=[backup], error=True)
    restored = run("profileImport", pwd, a, paths=[backup])["profile"]
    assert restored["id"] not in (p, q)
    assert restored["groups"] == opened["groups"] and not any(
        e["linked"] for e in restored["files"]
    )
    run("libraryLoad", profile=restored["id"], ids=[updated["id"]], error=True)
    sample.write_text("changed size")
    failed = run("libraryRelink", profile=restored["id"], paths=[other, sample], error=True)
    assert not any(e["linked"] for e in failed["profile"]["files"])
    sample.write_text("test")
    relinked = run("libraryRelink", profile=restored["id"], paths=[other, sample])["profile"]
    assert all(f["linked"] for f in relinked["files"])
    ungrouped = run("groupRemove", profile=restored["id"], id=group)["profile"]
    assert not ungrouped["groups"] and all(f["group"] == "" for f in ungrouped["files"])
    empty = run("libraryForget", profile=restored["id"], ids=[f["id"] for f in ungrouped["files"]])
    assert not empty["profile"]["files"] and sample.exists() and other.exists()
    run("lock")
    old = local.read_bytes()
    local.write_bytes(old[:-1] + bytes([old[-1] ^ 1]))
    assert run("profileOpen", b, id=p, error=True)["profile"] is None
    local.write_bytes(old)
    run("profileOpen", b, id=p)
    local.write_bytes(b"concurrent edit")
    state = run("groupRename", profile=p, id=group, name="Ne pas écrire", error=True)
    assert (
        state["profile"]["groups"][0]["name"] == "Contrats"
        and local.read_bytes() == b"concurrent edit"
    )
    if upgrade:
        # Removing a legacy profile must also retire its historical Secret Service factor.
        local.write_bytes(old)
        deleted = run("profileRemove", b, profile=p)
        assert not local.exists() and "secret Linux" not in deleted["message"]
        local.write_bytes(old)
        local.chmod(0o600)
        assert "Secret Service" in run("profileOpen", b, id=p, error=True)["message"]
    print("Desktop ring, profile isolation, rotation, atomic save, file tracking and backup passed")
finally:
    client.close()
    engine.wait(timeout=6)
    service.terminate()
    service.wait(timeout=6)
