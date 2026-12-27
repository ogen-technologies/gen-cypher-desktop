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
    global revision, current_protocol
    revision = 0
    current_protocol = binary == sys.argv[1]
    conn, child = socket.socketpair()
    conn.settimeout(20)
    proc = subprocess.Popen([binary, "--engine"], stdin=child)
    child.close()
    return proc, conn


def run(op, pw=b"", extra=b"", paths=(), error=False, lock_at=None, **args):
    global revision
    sent_lock = False
    access = {"revision": args.pop("_revision", revision)} if current_protocol else {}
    msg = (
        b"lock"
        if op == "lock"
        else json.dumps(
            {**access, "action": {"op": op, **args}, "paths": list(map(str, paths))}
        ).encode()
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
        if lock_at and not sent_lock and result.get("phase") == lock_at:
            client.sendall(struct.pack(">I", 4) + b"lock")
            sent_lock = True
        if result["kind"] == "state":
            if lock_at:
                assert sent_lock
                if not result.get("lockAck"):
                    assert result["fault"]["code"] == "INTERRUPTED"
                    continue
                assert not any(
                    result[k] for k in ("files", "key", "ring", "profile", "backupTest", "batch")
                )
            revision = result.get("revision", 0)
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
    # A late cancellation must never be applied to the next user request.
    client.sendall(struct.pack(">I", 6) + b"cancel")
    clean = run("init")
    assert not clean.get("fault") and not clean["ring"]
    assert run("init", paths=[sample], error=True)["fault"]["code"] == "INVALID"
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
    ctx = run("openDesktop", pwd, id=ring)
    selection = dict(profile=p, ids=[entries[0]["id"]], mode="replace", epoch=ctx["work"]["epoch"])
    modified = run("prepareBatch", **selection, error=True)
    assert not modified["batch"] and modified["work"]["matches"][entries[0]["id"]]["changed"]
    run("libraryLink", profile=p, id=entries[0]["id"], paths=[sample])
    refused = run("prepareBatch", **selection, error=True)
    assert refused["fault"]["code"] == "BACKUP_REQUIRED" and sample.exists()
    safety = base / "safety.kkey"
    run("export", pwd, id=key, paths=[safety])
    run("testBackup", b"incorrect passphrase", paths=[safety], error=True)
    tested = run("testBackup", pwd, paths=[safety])
    assert tested["backupTest"] == {"recovered": 1, "matching": 1}
    assert [k["id"] for k in tested["ring"]["keys"]] == [key]
    denied = run("prepareBatch", _revision=revision - 1, **selection, error=True)
    assert denied["fault"]["code"] == "STALE_OPERATION"
    plan = run("prepareBatch", **selection)["batch"]
    assert plan["entries"][0]["keys"] == [key]
    moved = safety.rename(base / "moved.kkey")
    interrupted = run("executeBatch", id=plan["token"], error=True)
    assert interrupted["fault"]["code"] == "BACKUP_REQUIRED"
    assert sample.read_text() == "different content"
    assert not interrupted["profile"]["files"][0].get("recovery")
    moved.rename(safety)
    run("testBackup", pwd, paths=[safety])
    plan = run("prepareBatch", **selection)["batch"]
    updated = run("executeBatch", id=plan["token"])["profile"]["files"][0]
    assert updated["recorded"] == [{"id": key, "bytes": 32}]
    run("executeBatch", id=plan["token"], error=True)
    assert (
        updated["encrypted"] and updated["name"].endswith(".gcypher") and updated["group"] == group
    )
    run("lock")
    q = run("profileNew", b, name="Second")["profile"]["id"]
    run("groupNew", profile=p, name="Interdit", error=True)
    run("libraryMove", profile=q, ids=[updated["id"]], error=True)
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
    run("libraryLink", profile=restored["id"], id=updated["id"], error=True)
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
    if not upgrade:
        # A batch with two keys on one file and a one-key exception on another.
        run("profileOpen", a, id=restored["id"])
        run("openDesktop", pwd, id=ring)
        extra = run("generate", name="Autre", keyBytes=64)
        key2 = extra["key"]
        context = dict(epoch=extra["work"]["epoch"], profile=restored["id"])
        chosen = run("add", paths=[sample, other])["files"]
        refs = [f["id"] for f in chosen]
        run("assignKeys", mode="common", keyIds=[key2, key], **context)
        run("assignKeys", mode="common", keyIds=[key, key], error=True, **context)
        run("assignKeys", mode="custom", ids=refs[1:], keyIds=[key2], **context)
        bad = run("prepareBatch", mode="copy", ids=refs, **context)["batch"]
        run("assignKeys", mode="custom", ids=refs[1:], keyIds=[], **context)
        run("executeBatch", id=bad["token"], paths=[base], error=True)
        run("prepareBatch", mode="copy", ids=refs, error=True, **context)
        run("assignKeys", mode="custom", ids=refs[1:], keyIds=[key2], **context)
        plan = run("prepareBatch", mode="copy", ids=refs, **context)["batch"]
        assert [e["keys"] for e in plan["entries"]] == [sorted([key, key2]), [key2]]
        out = base / "protected"
        out.mkdir()
        blocked = out / (other.name + ".gcypher")
        blocked.write_bytes(b"untouched")
        rejected = run("executeBatch", id=plan["token"], paths=[out], error=True)
        assert rejected["fault"]["code"] == "TARGET_EXISTS"
        rows = rejected["work"]["summary"]["rows"]
        assert [r["status"] for r in rows] == ["waiting", "error"] and rows[1]["retry"]
        assert (
            blocked.read_bytes() == b"untouched" and not (out / (sample.name + ".gcypher")).exists()
        )
        blocked.unlink()
        plan = run("prepareBatch", mode="copy", ids=refs, **context)["batch"]
        state = run("executeBatch", id=plan["token"], paths=[out])
        encrypted = [f["id"] for f in state["files"] if f["encrypted"]]
        assert len(encrypted) == 2
        assert (out / (sample.name + ".gcypher")).read_bytes().startswith(b"KRYPTD02")
        assert (out / (other.name + ".gcypher")).read_bytes().startswith(b"KRYPTD01")
        organized = run("librarySave", ids=encrypted, profile=restored["id"])
        saved = organized["profile"]
        assert [organized["work"]["savedIds"][i] for i in encrypted] == [
            f["id"] for f in saved["files"]
        ]
        assert len(saved["files"][0]["recorded"]) == 2
        encrypted = [f["id"] for f in saved["files"]]
        bundle = base / "selected.kring"
        run("exportSet", pwd, paths=[bundle], keyIds=[key2, key])
        traced = base / "traced.kprofile"
        run("profileBackup", pwd, paths=[traced], profile=saved["id"])
        assert key.encode() not in traced.read_bytes() and key2.encode() not in traced.read_bytes()
        closed = run("closeRing", **context)
        assert not closed["ring"] and closed["profile"] and len(closed["files"]) == 2
        assert not closed["work"]["matches"] and not closed["work"]["common"]
        run("session")
        run("resolveKeys", ids=encrypted, error=True, **context)
        current = run("import", pwd, paths=[bundle])
        context["epoch"] = current["work"]["epoch"]
        missing = run("delete", id=key)
        context["epoch"] = missing["work"]["epoch"]
        check = run("resolveKeys", ids=encrypted, **context)["work"]["matches"]
        assert check[encrypted[0]]["state"] == "missing" and check[encrypted[1]]["state"] == "ready"
        run("prepareBatch", mode="restore", ids=encrypted, error=True, **context)
        current = run("import", pwd, paths=[bundle])
        context["epoch"] = current["work"]["epoch"]
        plan = run("prepareBatch", mode="restore", ids=encrypted, **context)["batch"]
        recovered = base / "recovered"
        recovered.mkdir()
        run("executeBatch", id=plan["token"], paths=[recovered])
        for path in (sample, other):
            assert (recovered / path.name).read_bytes() == path.read_bytes()
        # Saving a selection moves its per-file choice, never the cleartext file itself.
        run("assignKeys", mode="custom", ids=refs[:1], keyIds=[key2], **context)
        organized = run("librarySave", profile=restored["id"], ids=refs)
        migrated = organized["work"]["savedIds"][refs[0]]
        assert organized["work"]["overrides"][migrated] == [key2] and sample.exists()
        assert refs[0] not in organized["work"]["overrides"]
        # A match cannot authorize a different file at the same path.
        (out / (sample.name + ".gcypher")).write_bytes(b"changed")
        changed = run("prepareBatch", mode="restore", ids=encrypted, error=True, **context)
        assert not changed["batch"] and changed["work"]["matches"][encrypted[0]]["state"] == "error"
        run("lock")
        linked = run("profileOpen", a, id=saved["id"])["profile"]
        assert linked["files"][0]["recorded"] == saved["files"][0]["recorded"]
        run("lock")
        portable = run("profileImport", pwd, a, paths=[traced])["profile"]
        assert not portable["files"][0]["linked"]
        assert portable["files"][0]["recorded"] == saved["files"][0]["recorded"]
        standalone = run("testBackup", pwd, paths=[bundle])
        assert standalone["ring"] is None and standalone["backupTest"] == {
            "recovered": 2,
            "matching": 0,
        }
        run("session")
        run("import", pwd, paths=[bundle])
        candidate = out / (other.name + ".gcypher")
        rejected = run(
            "libraryLink", profile=portable["id"], id=encrypted[0], paths=[candidate], error=True
        )
        assert rejected["fault"]["code"] == "IDENTITY_MISMATCH"
        assert not rejected["profile"]["files"][0]["linked"]
        accepted = run("libraryLink", profile=portable["id"], id=encrypted[1], paths=[candidate])
        assert accepted["profile"]["files"][1]["linked"]
        run("lock")

        # A full selection remains stable when a 257th path is refused.
        batch_dir = base / "batch"
        batch_dir.mkdir()
        many = [batch_dir / f"part-{i:03d}" for i in range(257)]
        for file in many:
            file.touch()
        run("session")
        epoch = run("import", pwd, paths=[safety])["work"]["epoch"]
        selected = run("add", paths=many[:256])["files"]
        assert len(selected) == 256
        assert run("add", paths=many[256:], error=True)["files"] == selected
        prepared = run("prepareBatch", ids=[f["id"] for f in selected], mode="copy", epoch=epoch)
        assert len(prepared["batch"]["entries"]) == 256
        run("clear")

        # Request a real priority lock after receiving the first chunk progress event.
        bulk = base / "bulk"
        bulk.write_bytes(bytes(4 * 1024 * 1024))
        origin = run("add", paths=[bulk])["files"][0]["id"]
        plan = run("prepareBatch", ids=[origin], mode="replace", epoch=epoch)["batch"]
        run("executeBatch", id=plan["token"], lock_at="encrypt")
        assert bulk.read_bytes() == bytes(4 * 1024 * 1024) and not (base / "bulk.gcypher").exists()
        run("session")
        epoch = run("import", pwd, paths=[safety])["work"]["epoch"]
        origin = run("add", paths=[bulk])["files"][0]["id"]
        plan = run("prepareBatch", ids=[origin], mode="copy", epoch=epoch)["batch"]
        done = run("executeBatch", id=plan["token"], paths=[out])
        encoded = next(f["id"] for f in done["files"] if f["encrypted"])
        plan = run("prepareBatch", ids=[encoded], mode="restore", epoch=epoch)["batch"]
        run("executeBatch", id=plan["token"], paths=[recovered], lock_at="decrypt")
        assert not (recovered / bulk.name).exists() and (out / "bulk.gcypher").is_file()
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
