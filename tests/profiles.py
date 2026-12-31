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
export_pattern = bytes([15, 11, 6, 9, 3, 5, 14, 8, 10, 4, 7, 12])
backup_secret = pwd if upgrade else export_pattern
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
    if op == "suspend":
        last = int(time.clock_gettime(time.CLOCK_BOOTTIME)) - args.get("idle", 0)
        msg = b"suspend:" + struct.pack(">Q", last)
    if op != "timeout":
        client.sendall(
            struct.pack(">I", len(msg))
            + msg
            + (pw.ljust(1025, b"\0") if op not in ("lock", "suspend") else b"")
            + (extra.ljust(1025, b"\0") if extra else b"")
        )
    if lock_at == "credentials":
        # These native commands have no progress events. Request a lock while
        # the worker is processing the confirmed credentials. Storage tests
        # independently cover revocation immediately before publication.
        time.sleep(0.08)
        client.sendall(struct.pack(">I", 4) + b"lock")
        sent_lock = True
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
            if error is not None:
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
    if not upgrade:
        # A mixed drop is one edit. An invalid ID or a duplicate cannot partially
        # move the saved reference or remove the temporary one from the queue.
        saved = run("librarySave", profile=p, ids=ids[:1])["profile"]["files"][0]
        ids[0] = saved["id"]
        local = data / (p + ".kpf")
        before_drop = local.read_bytes()
        for rejected in [ids + ["0" * 24], ids + [ids[1]]]:
            failed = run("librarySave", profile=p, id=group, ids=rejected, error=True)
            assert failed["profile"]["files"] == [saved] and len(failed["files"]) == 1
            assert local.read_bytes() == before_drop
        run("librarySave", profile=p, id="a" * 32, ids=ids, error=True)
    classified = run("librarySave", profile=p, id=group, ids=ids)
    entries = classified["profile"]["files"]
    if not upgrade:
        assert not classified["files"] and entries[0]["id"] == saved["id"]
        assert classified["work"]["savedIds"][ids[1]] == entries[1]["id"]
    assert len(entries) == 2 and all(e["group"] == group for e in entries)
    run("libraryMove", profile=p, ids=[entries[1]["id"]])
    if not upgrade:
        for bad in [pwd, export_pattern[:7], export_pattern + export_pattern[:1]]:
            run("profileBackup", bad, paths=[backup], profile=p, error=True)
            assert not backup.exists()
    run("profileBackup", backup_secret, paths=[backup], profile=p)
    assert backup.read_bytes()[:8] == (b"KRYPBK01" if upgrade else b"KRYPBK02")
    local = data / (p + ".kpf")
    for path in [local, backup, data / (ring + ".kds")]:
        assert path.stat().st_mode & 0o077 == 0
        body = path.read_bytes()
        for private in [
            pwd,
            a,
            export_pattern,
            b"Contrats",
            b"Confidentiel",
            str(sample).encode(),
            sample.name.encode(),
        ]:
            assert private not in body
    state = run("lock")
    assert not state["profile"] and not state["ring"] and not state["files"]
    assert "Confidentiel" not in json.dumps(state)
    if not upgrade:
        # A fresh lock acknowledgment alone cannot prove the canceled command
        # left the filesystem intact. Reopen using the original credentials.
        saved = local.read_bytes()
        aborted = base / "interrupted.kprofile"
        for action in ("profileBackup", "profilePattern", "profileRemove"):
            assert run("profileOpen", a, id=p)["profile"]["id"] == p
            if action == "profileBackup":
                run(action, export_pattern, profile=p, paths=[aborted], lock_at="credentials")
            elif action == "profilePattern":
                run(action, a, b, profile=p, lock_at="credentials")
            else:
                run(action, a, profile=p, lock_at="credentials")
            assert local.read_bytes() == saved and not aborted.exists()
        assert run("profileOpen", a, id=p)["profile"]["id"] == p
        run("lock")
        keyring = data / (ring + ".kds")
        saved = keyring.read_bytes()
        aborted = base / "interrupted.kring"
        run("openDesktop", pwd, id=ring)
        run("export", pwd, paths=[aborted], lock_at="credentials")
        assert keyring.read_bytes() == saved and not aborted.exists()
    client.close()
    assert engine.wait(timeout=5) == 0
    engine, client = launch()
    # A late cancellation must never be applied to the next user request.
    client.sendall(struct.pack(">I", 6) + b"cancel")
    clean = run("init")
    assert not clean.get("fault") and not clean["ring"]
    assert run("init", paths=[sample], error=True)["fault"]["code"] == "INVALID"
    run("openDesktop", b"wrong password", id=ring, error=True)
    opened_ring = run("openDesktop", pwd, id=ring)
    assert opened_ring["key"] == key
    epoch = opened_ring["work"]["epoch"]
    raw_ring = (data / (ring + ".kds")).read_bytes()
    hint = {"id": ring, "desktop": True, "color": "amber"}
    assert opened_ring["ring"]["color"] == "auto"
    assert opened_ring["ring"]["keys"][0]["color"] == "auto"
    run("setKeyColor", id=key, color="violet", epoch="0" * 32, error=True)
    run("setRingColor", id="0" * 32, color="blue", epoch=epoch, error=True)
    run("setKeyColor", id="0" * 32, color="blue", epoch=epoch, error=True)
    run("setRingColor", id=ring, color="amber", epoch=epoch)
    colored = run("setKeyColor", id=key, color="violet", epoch=epoch)
    assert colored["ring"]["keys"][0]["color"] == "violet"
    assert colored["key"] == key and colored["work"]["epoch"] == epoch
    assert (data / (ring + ".kds")).read_bytes() == raw_ring
    colors = data / (ring + ".kds.colors")
    assert colors.stat().st_mode & 0o077 == 0
    assert all(value not in colors.read_bytes() for value in (key.encode(), b"violet", b"Dossier"))
    hidden = run("lock")
    assert hidden["ringColors"] == [hint]
    assert key not in json.dumps(hidden) and "violet" not in json.dumps(hidden)
    run("setKeyColor", id=key, color="mint", epoch=epoch, error=True)
    client.close()
    assert engine.wait(timeout=5) == 0
    engine, client = launch()
    assert run("init")["ringColors"] == [hint]
    reopened = run("openDesktop", pwd, id=ring)
    assert reopened["ring"]["color"] == "amber" and reopened["ring"]["keys"][0]["color"] == "violet"
    run("setKeyColor", id=key, color="mint", epoch=epoch, error=True)
    epoch = reopened["work"]["epoch"]
    run("setRingColor", id=ring, color="auto", epoch=epoch)
    cleared = run("setKeyColor", id=key, color="auto", epoch=epoch)
    assert cleared["ringColors"] == [] and cleared["ring"]["keys"][0]["color"] == "auto"
    if upgrade:
        assert not (base / "data" / "gen-cypher-desktop").exists()
    assert run("profileOpen", b, id=p, error=True)["profile"] is None
    opened = run("profileOpen", a, id=p)["profile"]
    assert opened["files"][0]["group"] == group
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
    context = dict(epoch=selection["epoch"], id=key, color="mint")
    run("setKeyColor", **context, error=True)
    updated_color = run("setKeyColor", profile=p, **context)
    assert updated_color["ring"]["keys"][0]["covered"]
    assert updated_color["work"]["common"] == tested["work"]["common"]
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
    run("prepareProfileRemoval", ids=[q], error=True)
    run("prepareProfileRemoval", ids=[p], error=True)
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
    if not upgrade:
        rejected = run("profileImport", a, a, paths=[backup], error=True)
        assert not rejected["profile"] and rejected["fault"]["code"] == "AUTHENTICATION"
        altered = base / "invalid.kprofile"
        payload = backup.read_bytes()
        for invalid in [b"KRYPBK01" + payload[8:], payload[:-1], payload[:12]]:
            altered.write_bytes(invalid)
            assert not run("profileImport", backup_secret, a, paths=[altered], error=True)[
                "profile"
            ]
    restored = run("profileImport", backup_secret, a, paths=[backup])["profile"]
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
        run("profileBackup", export_pattern, paths=[traced], profile=saved["id"])
        assert key.encode() not in traced.read_bytes() and key2.encode() not in traced.read_bytes()
        closed = run("closeRing", **context)
        assert not closed["ring"] and closed["profile"] and len(closed["files"]) == 2
        assert not closed["work"]["matches"] and not closed["work"]["common"]
        run("session")
        run("resolveKeys", ids=encrypted, error=True, **context)
        current = run("import", pwd, paths=[bundle])
        context["epoch"] = current["work"]["epoch"]
        # A renderer intent alone cannot remove a key, even at the current revision.
        run("delete", id=key, **context, error=True)
        run("commitKeyRemoval", id=key, covered=False, **context, error=True)
        missing = run("commitKeyRemoval", id=key, covered=True, **context)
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
        portable = run("profileImport", export_pattern, a, paths=[traced])["profile"]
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

        # A temporary preference never touches the persisted ring or its proof.
        before_color = colors.read_bytes()
        assert run("setKeyColor", id=key, color="pink", epoch=epoch)["ring"]["keys"][0]["covered"]
        assert colors.read_bytes() == before_color

        # The real engine must reject a world-writable parent at preflight.
        # Also exercise the usual Ubuntu umask 0002 in a disposable directory.
        folder = base / "replacement"
        folder.mkdir()
        note = folder / "note.txt"
        note.write_bytes(b"disposable")
        note.chmod(0o664)
        folder.chmod(0o777)
        item_id = run("add", paths=[note])["files"][0]["id"]
        request = dict(ids=[item_id], mode="replace", epoch=epoch)
        plan = run("prepareBatch", **request)["batch"]
        blocked = run("executeBatch", id=plan["token"], error=True)
        assert blocked["fault"]["code"] == "SHARED_DIRECTORY"
        assert note.read_bytes() == b"disposable" and list(folder.iterdir()) == [note]
        folder.chmod(0o775)
        plan = run("prepareBatch", **request)["batch"]
        result = run("executeBatch", id=plan["token"], error=None)
        if result["error"]:
            # CI may use a shared group, an ACL, or an external directory service.
            assert result["fault"]["code"] in {"UNSAFE_REPLACEMENT", "REPLACEMENT_ACL"}
            assert note.read_bytes() == b"disposable" and list(folder.iterdir()) == [note]
            print("0775/0664 replacement refused by local account policy")
        else:
            assert not note.exists() and (folder / "note.txt.gcypher").is_file()
            print("0775/0664 replacement verified in the isolated engine")
        assert folder.stat().st_mode & 0o777 == 0o775
        run("clear")

        # Request a real priority lock after receiving the first chunk progress event.
        bulk = base / "bulk"
        bulk.write_bytes(bytes(4 * 1024 * 1024))
        origin = run("add", paths=[bulk])["files"][0]["id"]
        plan = run("prepareBatch", ids=[origin], mode="replace", epoch=epoch)["batch"]
        run("executeBatch", id=plan["token"], lock_at="encrypt")
        assert bulk.read_bytes() == bytes(4 * 1024 * 1024) and not (base / "bulk.gcypher").exists()
        run("session")
        fresh = run("import", pwd, paths=[safety])
        assert fresh["ring"]["keys"][0]["color"] == "auto"
        epoch = fresh["work"]["epoch"]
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
    run("lock")
    if not upgrade:
        # A corrupt private profile is still removable. The keyring, source
        # documents, exports and every unselected profile must stay in place.
        orphan = run("profileNew", a, name="Disposable")["profile"]["id"]
        orphan_path = data / (orphan + ".kpf")
        orphan_bytes = orphan_path.read_bytes()
        run("lock")
        orphan_path.write_bytes(b"damaged")
        untouched = {f: f.read_bytes() for f in [data / (ring + ".kds"), backup, other]}
        fake = "c" * 32
        link = data / (fake + ".kpf")
        link.symlink_to(other)
        for invalid in [[], [p, p], [p, fake], [ring], ["../not-an-id"]]:
            run("prepareProfileRemoval", ids=invalid, error=True)
        link.unlink()
        os.link(other, link)
        run("prepareProfileRemoval", ids=[fake], error=True)
        link.unlink()

        def removal():
            plan = run("prepareProfileRemoval", ids=[orphan, p])["profileRemoval"]
            assert plan["ids"] == [orphan, p] and len(plan["token"]) == 32
            assert orphan_path.is_file() and local.is_file()
            return plan["token"]

        token = removal()
        run("commitProfileRemoval", id="0" * 32, error=True)
        run("commitProfileRemoval", id=token, error=True)
        token = removal()
        run("lock")
        run("commitProfileRemoval", id=token, error=True)
        token = removal()
        run("init")
        run("commitProfileRemoval", id=token, error=True)
        token = removal()
        run("commitProfileRemoval", id=token, _revision=revision - 1, error=True)
        run("commitProfileRemoval", id=token, error=True)
        token = removal()
        local.write_bytes(b"another concurrent edit")
        run("commitProfileRemoval", id=token, error=True)
        assert orphan_path.read_bytes() == b"damaged"
        before_ids = set(run("init")["profiles"])
        token = removal()
        deleted = run("commitProfileRemoval", id=token)
        assert set(deleted["profiles"]) == before_ids - {orphan, p}
        assert not orphan_path.exists() and not local.exists()
        assert {f: f.read_bytes() for f in untouched} == untouched
        run("commitProfileRemoval", id=token, error=True)
        orphan_path.write_bytes(orphan_bytes)
        orphan_path.chmod(0o600)
        assert "Secret Service" in run("profileOpen", a, id=orphan, error=True)["message"]
    if upgrade:
        # Removing a legacy profile must also retire its historical Secret Service factor.
        local.write_bytes(old)
        plan = run("prepareProfileRemoval", ids=[p])["profileRemoval"]
        deleted = run("commitProfileRemoval", id=plan["token"])
        assert not local.exists() and "secret Linux" not in deleted["message"]
        local.write_bytes(old)
        local.chmod(0o600)
        assert "Secret Service" in run("profileOpen", b, id=p, error=True)["message"]
    if not upgrade:
        # Persistent ring, second key, old password, wrong/stale attempts,
        # explicit update followed by recovery in a completely fresh session.
        run("lock")
        path = base / "journey.kring"
        journey = run("newDesktop", pwd, name="Journeys")["ring"]["id"]
        first = run("generate", name="first", keyBytes=32)["key"]
        run("export", pwd, paths=[path])
        initial = path.read_bytes()
        meta = path.stat()
        expected = [
            meta.st_dev,
            meta.st_ino,
            meta.st_size,
            *divmod(meta.st_mtime_ns, 10**9),
            *divmod(meta.st_ctime_ns, 10**9),
        ]
        added = run("generate", name="second", keyBytes=64)
        second = added["key"]
        assert [k["saved"] for k in added["ring"]["keys"]] == [True, False]
        update = {
            "paths": [path],
            "epoch": added["work"]["epoch"],
            "profile": "",
            "expected": expected,
        }
        run("updateBundle", pwd, **{**update, "epoch": "0" * 32}, error=True)
        run("updateBundle", pwd, **{**update, "profile": "a" * 32}, error=True)
        bad = run("updateBundle", b"unrelated password", **update, error=True)
        assert bad["fault"]["code"] == "AUTHENTICATION"
        assert path.read_bytes() == initial and not bad["ring"]["keys"][1]["saved"]
        success = run("updateBundle", pwd, **update)
        assert all(k["saved"] and k["covered"] for k in success["ring"]["keys"])
        assert path.read_bytes() != initial
        run("updateBundle", pwd, **update, error=True)
        run("lock")
        assert run("testBackup", pwd, paths=[path])["backupTest"] == {"recovered": 2, "matching": 0}
        run("session")
        restored = run("import", pwd, paths=[path])["ring"]["keys"]
        assert {k["id"]: k["bytes"] for k in restored} == {first: 32, second: 64}
        # Reconnect an encrypted verification record to the exact portable bytes.
        run("lock")
        live = run("openDesktop", pwd, id=journey)
        assert all(k["covered"] and k["tracked"] for k in live["ring"]["keys"])
        context = {"id": journey, "desktop": True, "epoch": live["work"]["epoch"]}
        checks = data / (journey + ".kds.checks")
        raw = checks.read_bytes()
        assert raw[:8] == b"GCDBKP01" and path.name.encode() not in raw and pwd not in raw
        assert first.encode() not in raw and b"Journeys" not in raw
        assert checks.stat().st_mode & 0o077 == 0
        assert not live["ring"]["checksMemoryOnly"]
        # A damaged receipt index never unlocks replacement or breaks the catalog.
        run("lock")
        checks.write_bytes(raw[:-1] + bytes([raw[-1] ^ 1]))
        damaged = run("openDesktop", pwd, id=journey)
        assert damaged["ring"]["checksMemoryOnly"]
        assert not any(key["covered"] for key in damaged["ring"]["keys"])
        assert all(key["covered"] for key in run("testBackup", pwd, paths=[path])["ring"]["keys"])
        assert checks.read_bytes() != raw
        run("lock")
        checks.unlink()
        historical = run("openDesktop", pwd, id=journey)
        assert all(k["saved"] and not k["covered"] for k in historical["ring"]["keys"])
        assert run("testBackup", pwd, paths=[path])["backupTest"]["matching"] == 2
        run("lock")
        raw = checks.read_bytes()
        live = run("openDesktop", pwd, id=journey)
        context["epoch"] = live["work"]["epoch"]
        assert all(k["covered"] for k in live["ring"]["keys"])
        run("rename", id=first, name="First key renamed")
        live = run("setRingColor", id=journey, epoch=context["epoch"], color="blue")
        assert all(k["covered"] for k in live["ring"]["keys"])
        assert checks.read_bytes() == raw
        run("lock")
        client.close()
        assert engine.wait(timeout=5) == 0
        engine, client = launch()
        live = run("openDesktop", pwd, id=journey)
        assert all(k["covered"] for k in live["ring"]["keys"])
        context["epoch"] = live["work"]["epoch"]
        run("prepareRingRemoval", **{**context, "epoch": "a" * 32}, error=True)
        run("prepareRingRemoval", **{**context, "desktop": False}, error=True)
        run("prepareRingRemoval", **{**context, "id": ring}, error=True)
        run("prepareRingRemoval", **{**context, "profile": "a" * 32}, error=True)
        other_copy = base / "other-copy.kring"
        original_bytes = path.read_bytes()
        other_copy.write_bytes(original_bytes)
        run("testBackup", pwd, paths=[other_copy])
        other_copy.unlink()
        assert all(k["covered"] for k in run("init")["ring"]["keys"])
        # A renamed or altered copy can never authorize removal by its name alone.
        candidate = run("prepareRingRemoval", **context)["ringRemoval"]
        assert candidate["opened"] and candidate["id"] == journey
        path.write_bytes(original_bytes[:-1] + bytes([original_bytes[-1] ^ 1]))
        code = journey[:12].encode()
        rejected = run("commitRingRemoval", code, id=candidate["token"], error=True)
        assert rejected["fault"]["code"] == "RING_BACKUP_REQUIRED"
        run("lock")
        changed = run("openDesktop", pwd, id=journey)
        assert all(
            k["saved"] and k["tracked"] and not k["covered"] for k in changed["ring"]["keys"]
        )
        context["epoch"] = changed["work"]["epoch"]
        run("prepareRingRemoval", **context, error=True)
        path.write_bytes(original_bytes)
        assert all(k["covered"] for k in run("init")["ring"]["keys"])
        # Neither the save history nor a valid backup for another key is sufficient.
        third = run("generate", name="New after export", keyBytes=32)["key"]
        current = run("init")
        context["epoch"] = current["work"]["epoch"]
        assert [k["covered"] for k in current["ring"]["keys"]] == [True, True, False]
        assert (
            run("prepareRingRemoval", **context, error=True)["fault"]["code"]
            == "RING_BACKUP_REQUIRED"
        )
        single = base / "third.kkey"
        run("export", pwd, id=third, paths=[single])
        run("lock")
        fresh = run("openDesktop", pwd, id=journey)
        context["epoch"] = fresh["work"]["epoch"]
        assert all(k["covered"] for k in fresh["ring"]["keys"])
        # A medium disconnected while the covered-key dialog is open must
        # not silently convert the operation to deletion without a backup.
        removal = dict(id=third, epoch=context["epoch"], profile="", covered=True)
        detached = single.with_suffix(".offline")
        single.rename(detached)
        refused = run("commitKeyRemoval", **removal, error=True)
        assert refused["fault"]["code"] == "KEY_BACKUP_CHANGED"
        assert third in [k["id"] for k in refused["ring"]["keys"]]
        detached.rename(single)
        assert all(k["covered"] for k in run("init")["ring"]["keys"])
        run("add", paths=[sample])
        plan = run("prepareRingRemoval", **context)["ringRemoval"]
        catalog = data / (journey + ".kds")
        catalog_bytes = catalog.read_bytes()
        removed = run("commitRingRemoval", code, id=plan["token"])
        assert removed["ring"] is None and not removed["key"] and removed["files"]
        assert journey not in removed["desktopRings"] and "secret Linux" not in removed["message"]
        assert (
            not catalog.exists()
            and not checks.exists()
            and not (data / (journey + ".kds.colors")).exists()
        )
        assert path.read_bytes() == original_bytes and single.is_file()
        catalog.write_bytes(catalog_bytes)
        catalog.chmod(0o600)
        assert "Secret Service" in run("openDesktop", pwd, id=journey, error=True)["message"]
        catalog.unlink()
        assert run("openDesktop", pwd, id=ring)["ring"]["id"] == ring
        run("lock")

        # Lost TPM access, identical public ID in both providers, private test store.
        locked_file = data / (ring + ".kdb")
        locked_file.write_bytes(b"corrupt")
        locked_file.chmod(0o600)
        shadow = data / (ring + ".kdb.colors")
        shadow.symlink_to(other)
        args = {"id": ring, "desktop": False, "epoch": ""}

        def locked_plan():
            pending = run("prepareRingRemoval", **args)["ringRemoval"]
            assert not pending["opened"] and not pending["desktop"]
            assert pending["code"] == ring[:12].upper()
            return pending["token"]

        typed = ring[:12].encode()
        token = locked_plan()
        run("commitRingRemoval", b"wrong code", id=token, error=True)
        run("commitRingRemoval", typed, id=token, error=True)
        token = locked_plan()
        run("lock")
        run("commitRingRemoval", typed, id=token, error=True)
        token = locked_plan()
        run("init")
        run("commitRingRemoval", typed, id=token, error=True)
        token = locked_plan()
        cls = locked_file.rename(base / "renamed")
        locked_file.write_bytes(b"changed")
        locked_file.chmod(0o600)
        run("commitRingRemoval", typed, id=token, error=True)
        assert locked_file.read_bytes() == b"changed"
        locked_file.unlink()
        locked_file.symlink_to(other)
        run("prepareRingRemoval", **args, error=True)
        locked_file.unlink()
        os.link(other, locked_file)
        run("prepareRingRemoval", **args, error=True)
        locked_file.unlink()
        cls.rename(locked_file)
        token = locked_plan()
        result = run("commitRingRemoval", typed, id=token)
        assert ring not in result["rings"] and ring in result["desktopRings"]
        assert shadow.is_symlink() and other.is_file() and not locked_file.exists()
        assert run("openDesktop", pwd, id=ring)["ring"]["id"] == ring
        print("Verified backup continuity, automatic reconnection and scoped keyring removal")
        # Two independent desktop catalogs, one AND policy, then a restored duplicate.
        run("lock")
        docs = base / "cross-ring.txt"
        docs.write_text("scoped restoration")
        alpha = run("newDesktop", pwd, name="Alpha")["ring"]["id"]
        first = run("generate", name="Commun", keyBytes=32)["key"]
        safety_a = base / "alpha.kring"
        run("export", pwd, paths=[safety_a])
        before = run("add", paths=[docs])
        file = before["files"][0]["id"]
        assert before["work"]["common"] == [first]
        beta = run("newDesktop", pwd, name="Beta")["ring"]["id"]
        opened = run("generate", name="Commun", keyBytes=64)
        second = opened["key"]
        assert opened["otherRings"][0]["id"] == alpha
        assert opened["work"]["common"] == [first] and opened["files"] == before["files"]
        run("openDesktop", pwd, id=alpha, error=True)
        run("assignKeys", mode="common", keyIds=[first], epoch=before["work"]["epoch"], error=True)
        profile = run("profileNew", a, name="Multiple")["profile"]["id"]
        ctx = {"epoch": opened["work"]["epoch"], "profile": profile}
        run("prepareLockedRingRemoval", id=alpha, desktop=True, error=True, **ctx)
        run("assignKeys", mode="common", keyIds=[second, first], **ctx)
        run("prepareBatch", mode="replace", ids=[file], error=True, **ctx)
        run("export", pwd, paths=[base / "beta.kring"])
        run("prepareBatch", mode="replace", ids=[file], **ctx)
        swapped = run("focusRing", id=alpha, desktop=True, **ctx)
        assert swapped["ring"]["id"] == alpha and swapped["otherRings"][0]["id"] == beta
        assert sorted(swapped["work"]["common"]) == sorted([first, second])
        assert swapped["work"]["epoch"] == ctx["epoch"]
        plan = run("prepareBatch", mode="copy", ids=[file], **ctx)["batch"]
        batch = run("executeBatch", id=plan["token"], paths=[base])
        copied = next(f for f in batch["files"] if f["encrypted"])
        assert {k["id"] for k in copied["recorded"]} == {first, second}
        saved = run("librarySave", ids=[copied["id"]], profile=profile)["profile"]["files"][0]
        assert saved["recorded"] == copied["recorded"]
        ids = [saved["id"]]
        stale = run("prepareBatch", mode="restore", ids=ids, **ctx)["batch"]
        closed = run("closeRing", **ctx)
        assert closed["ring"]["id"] == beta and closed["work"]["common"] == []
        assert closed["files"][0]["id"] == file and not closed["otherRings"]
        run("executeBatch", id=stale["token"], paths=[base], error=True)
        ctx["epoch"] = closed["work"]["epoch"]
        missing = run("resolveKeys", ids=ids, **ctx)["work"]["matches"][saved["id"]]
        assert missing["state"] == "missing" and missing["found"] == [second]
        run("copyText", id=ids[0], error=True, **ctx)
        run("prepareBatch", mode="copy", ids=[file], error=True, **ctx)
        run("closeRing", **ctx)
        assert not run("openDesktop", pwd, id=alpha)["work"]["common"]
        locked = run("lock")
        assert not locked["ring"] and not locked["otherRings"] and not locked["files"]
        run("profileOpen", a, id=profile)
        run("openDesktop", pwd, id=beta)
        back = run("openDesktop", pwd, id=alpha)
        ctx["epoch"] = back["work"]["epoch"]
        ready = run("resolveKeys", ids=ids, **ctx)["work"]["matches"][ids[0]]
        assert ready["state"] == "ready" and set(ready["found"]) == {first, second}
        plan = run("prepareBatch", mode="restore", ids=ids, **ctx)["batch"]
        directory = base / "cross-ring"
        directory.mkdir()
        run("executeBatch", id=plan["token"], paths=[directory])
        assert (directory / docs.name).read_bytes() == docs.read_bytes()
        run("session")
        duplicate = run("import", pwd, paths=[safety_a])
        assert len(duplicate["otherRings"]) == 2 and duplicate["ring"]["id"] == "temp"
        ctx["epoch"] = duplicate["work"]["epoch"]
        tested = run("testOpenBackups", pwd, paths=[safety_a], **ctx)
        assert tested["backupTest"] == {"matching": 1, "recovered": 1, "allOpen": True}
        run("assignKeys", mode="common", keyIds=[first, second], **ctx)
        run("focusRing", id=alpha, desktop=True, **ctx)
        kept = run("closeRing", **ctx)
        assert sorted(kept["work"]["common"]) == sorted([first, second])
        ctx["epoch"] = kept["work"]["epoch"]
        assert run("resolveKeys", ids=ids, **ctx)["work"]["matches"][ids[0]]["state"] == "ready"
        assert not run("lock")["otherRings"]
        # A local profile alone grants no access. Each open catalog must opt
        # in with its own password. Incomplete authorization falls back to lock.
        run("profileOpen", a, id=profile)
        first_open = run("openResumable", pwd, id=alpha, desktop=True, profile=profile)
        assert first_open["resumeReady"] and first_open["sessionPhase"] == "unlocked"
        assert not run("openDesktop", pwd, id=beta)["resumeReady"]
        assert run("suspend", error=True)["sessionPhase"] == "locked"
        run("resume", a, error=True)
        run("profileOpen", a, id=profile)
        run("openResumable", pwd, id=beta, desktop=True, profile=profile)
        fresh = run("openDesktop", pwd, id=alpha)
        ctx["epoch"] = fresh["work"]["epoch"]
        run("authorizeResume", b"unrelated password", id=alpha, desktop=True, **ctx, error=True)
        enabled = run("authorizeResume", pwd, id=alpha, desktop=True, **ctx)
        assert enabled["resumeReady"]
        tmp = run("add", paths=[docs])
        run("assignKeys", mode="common", keyIds=[first, second], **ctx)
        custom = tmp["files"][0]["id"]
        run("assignKeys", mode="custom", ids=[custom], keyIds=[second], **ctx)
        old = run("prepareBatch", mode="restore", ids=ids, **ctx)["batch"]
        paused = run("suspend", idle=300)
        assert paused["sessionPhase"] == "suspended" and paused["lockAck"]
        assert 0 < paused["resumeSeconds"] <= 1500 and paused["resumeAttempts"] == 3
        for state in (
            paused, run("init"), run("generate", name="No", keyBytes=32, error=True),
            run("profileOpen", a, id=profile, error=True), run("session", error=True),
            run("executeBatch", id=old["token"], paths=[directory], error=True),
        ):
            assert state["sessionPhase"] == "suspended"
            assert not any(state.get(k) for k in ("files", "profiles", "profile", "ring", "otherRings",
                                                  "rings", "desktopRings", "key", "batch", "clipboardMs"))
            assert all(value not in json.dumps(state) for value in (alpha, beta, profile, first, second))
        assert run("resume", b, error=True)["resumeAttempts"] == 2
        resumed = run("resume", a)
        assert resumed["sessionPhase"] == "unlocked" and resumed["ring"]["id"] == alpha
        assert resumed["sessionDeadline"] == enabled["sessionDeadline"]
        assert resumed["work"]["epoch"] != ctx["epoch"] and resumed["files"] == tmp["files"]
        assert set(resumed["work"]["common"]) == {first, second}
        assert resumed["work"]["overrides"][custom] == [second]
        assert resumed["ring"]["confirmationRequired"] and resumed["otherRings"][0]["confirmationRequired"]
        run("resolveKeys", ids=ids, **ctx, error=True)
        ctx["epoch"] = resumed["work"]["epoch"]
        assert run("resolveKeys", ids=ids, **ctx)["work"]["matches"][ids[0]]["state"] == "ready"
        denied = base / "blocked-export.kring"
        assert run("export", pwd, paths=[denied], error=True)["fault"]["code"] == "PASSWORD_REQUIRED"
        assert not denied.exists()
        run("prepareRingRemoval", id=alpha, desktop=True, **ctx, error=True)
        run("confirmRing", pwd, id=alpha, desktop=True, **ctx)
        assert not run("disableResume", **ctx)["resumeReady"]
        run("focusRing", id=beta, desktop=True, **ctx)
        run("export", pwd, paths=[denied], error=True)
        run("closeRing", **ctx)
        ctx["epoch"] = run("init")["work"]["epoch"]
        run("authorizeResume", pwd, id=alpha, desktop=True, **ctx)
        run("suspend", idle=1797)
        expired = run("timeout")
        assert expired["lockAck"] and expired["sessionPhase"] == "locked"
        run("resume", a, error=True)
        for case in ("lock", "changed", "credentials", "attempts"):
            run("profileOpen", a, id=profile)
            run("openResumable", pwd, id=alpha, desktop=True, profile=profile)
            run("suspend")
            if case == "lock":
                locked = run("lock")
            elif case == "changed":
                catalog = data / (alpha + ".kds")
                before = catalog.read_bytes()
                catalog.write_bytes(before + b"changed")
                try:
                    locked = run("resume", a, error=True)
                finally:
                    catalog.write_bytes(before)
            elif case == "credentials":
                locked = run("resume", a, lock_at="credentials")
            else:
                for left in (2, 1):
                    assert run("resume", b, error=True)["resumeAttempts"] == left
                locked = run("resume", b, error=True)
            assert locked["sessionPhase"] == "locked" and locked["lockAck"]
            run("resume", a, error=True)
        print("Verified multi-ring suspension, scope, isolation, password step-up and expiry")
        print(
            "Multiple keyrings, cross-ring traces, partial lock, duplicate and backup coverage verified"
        )
    print("Desktop ring, profile isolation, rotation, atomic save, file tracking and backup passed")
finally:
    client.close()
    engine.wait(timeout=6)
    service.terminate()
    service.wait(timeout=6)
