"""Test portable key and file interoperability using two locally built, trusted engines."""

import json
import os
import socket
import struct
import subprocess
import sys
import tempfile
from contextlib import contextmanager
from pathlib import Path


@contextmanager
def session(base: Path, binary: str, pos: int, revisioned: bool = True):
    password = b"fixture passphrase, not a real key"
    client, child = socket.socketpair()
    client.settimeout(20)
    engine = subprocess.Popen(
        [binary, "--engine"],
        stdin=child,
        env={**os.environ, "HOME": str(base), "XDG_DATA_HOME": str(base / str(pos))},
    )
    child.close()

    revision = 0

    def run(op, paths=(), error=False, *, events=None, **kw):
        nonlocal revision
        version = {"revision": revision} if revisioned else {}
        body = json.dumps(
            {**version, "action": {"op": op, **kw}, "paths": list(map(str, paths))}
        ).encode()
        secret = password if op in ("import", "export", "updateBundle", "testBackup") else b""
        client.sendall(struct.pack(">I", len(body)) + body + secret.ljust(1025, b"\x00"))
        while True:
            (size,) = struct.unpack(">I", client.recv(4, socket.MSG_WAITALL))
            result = json.loads(client.recv(size, socket.MSG_WAITALL))
            assert result["kind"] != "fatal", result
            if result["kind"] == "state":
                revision = result.get("revision", 0)
                assert result["error"] == error, result
                return result
            if events is not None:
                events.append(result)

    try:
        run("session")
        yield run
    finally:
        client.close()
        assert engine.wait(timeout=5) == 0


def update_backup(base: Path, old: str, new: str):
    bundle = base / "existing.kring"
    with session(base, old, 0) as run:
        a = run("generate", name="First", keyBytes=32)["key"]
        run("export", [bundle])
    with session(base, new, 1) as run:
        run("import", [bundle])
        state = run("generate", name="Second", keyBytes=64)
        b = state["key"]
        m = bundle.stat()
        expected = [
            m.st_dev,
            m.st_ino,
            m.st_size,
            *divmod(m.st_mtime_ns, 10**9),
            *divmod(m.st_ctime_ns, 10**9),
        ]
        run("updateBundle", [bundle], epoch=state["work"]["epoch"], profile="", expected=expected)
    for pos, binary in enumerate((old, new), 2):
        with session(base, binary, pos) as run:
            assert run("testBackup", [bundle])["backupTest"] == {"recovered": 2, "matching": 0}
            restored = run("import", [bundle])["ring"]["keys"]
            assert {k["id"]: k["bytes"] for k in restored} == {a: 32, b: 64}


def roundtrip(base: Path, source: str, destination: str, width: int):
    # Only 0.1.0 pre-dates explicit key sizes and the bytes field.
    legacy = "0.1.0"
    data = b"Gen-Cypher Desktop interoperability v1"
    # Older builds restore an unknown suffix as <name>.restaure.
    old_first = Path(source).name != "gen-cypher-desktop"
    modern_name = (
        Path(source).name == "before-atelier" or Path(destination).name == "before-atelier"
    )
    encrypted = base / ("doc.krypted" if old_first and not modern_name else "doc.gcypher")
    sample = base / "doc"
    sample.write_bytes(data)
    saved = base / "key.kkey"
    bundle = base / "all.kring"
    restored = base / "out"
    restored.mkdir()
    for pos, binary in enumerate((source, destination)):
        with session(base, binary, pos, revisioned=binary == sys.argv[2]) as run:

            def batch(mode, destination, selected):
                if binary == sys.argv[2]:
                    job = run(
                        "prepareBatch",
                        mode=mode,
                        epoch=selected["work"]["epoch"],
                        ids=[f["id"] for f in selected["files"]],
                    )["batch"]
                    return run("executeBatch", [destination], id=job["token"])
                return run(mode, [destination])

            if pos == 0:
                opts = {} if Path(binary).name == legacy else {"keyBytes": width}
                key = run("generate", name="Interop", **opts)["key"]
                run("export", [saved], id=key)
                run("export", [bundle])
                batch("copy", base, run("add", [sample]))
            else:
                for backup in [saved, bundle]:
                    state = run("import", [backup])
                    assert state["key"] == key
                    assert len(state["ring"]["keys"]) == 1
                    if Path(binary).name != legacy:
                        assert state["ring"]["keys"][0]["bytes"] == width
                batch("restore", restored, run("add", [encrypted]))
                name = "doc" if old_first or modern_name else "doc.gcypher.restaure"
                assert (restored / name).read_bytes() == data


if __name__ == "__main__":
    old, new, size = sys.argv[1:]
    if size == "update":
        with tempfile.TemporaryDirectory() as folder:
            update_backup(Path(folder), old, new)
        print("Updated the previous .kring and recovered both key sizes in both versions")
        sys.exit(0)
    width = int(size)
    assert width in (32, 64)
    for first in (True, False):
        with tempfile.TemporaryDirectory() as folder:
            roundtrip(Path(folder), old if first else new, new if first else old, width)
    print(f"K{width * 8} .kkey, .kring, .krypted and .gcypher verified in both directions")
