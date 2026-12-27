"""Test portable key and file interoperability using two locally built, trusted engines."""

import json
import os
import socket
import struct
import subprocess
import sys
import tempfile
from pathlib import Path


def roundtrip(base: Path, source: str, destination: str, width: int):
    # Only 0.1.0 pre-dates explicit key sizes and the bytes field.
    legacy = "0.1.0"
    password = b"fixture passphrase, not a real key"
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
        client, child = socket.socketpair()
        client.settimeout(20)
        engine = subprocess.Popen(
            [binary, "--engine"],
            stdin=child,
            env={**os.environ, "HOME": str(base), "XDG_DATA_HOME": str(base / str(pos))},
        )
        child.close()

        revision = 0

        def run(op, paths=(), **kw):
            nonlocal revision
            version = {"revision": revision} if binary == sys.argv[2] else {}
            body = json.dumps(
                {**version, "action": {"op": op, **kw}, "paths": list(map(str, paths))}
            ).encode()
            secret = password if op in ("import", "export") else b""
            client.sendall(struct.pack(">I", len(body)) + body + secret.ljust(1025, b"\x00"))
            while True:
                (size,) = struct.unpack(">I", client.recv(4, socket.MSG_WAITALL))
                result = json.loads(client.recv(size, socket.MSG_WAITALL))
                assert result["kind"] != "fatal", result
                if result["kind"] == "state":
                    revision = result.get("revision", 0)
                    assert not result["error"], result
                    return result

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

        try:
            run("session")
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
        finally:
            client.close()
            assert engine.wait(timeout=5) == 0


if __name__ == "__main__":
    old, new, size = sys.argv[1:]
    width = int(size)
    assert width in (32, 64)
    for first in (True, False):
        with tempfile.TemporaryDirectory() as folder:
            roundtrip(Path(folder), old if first else new, new if first else old, width)
    print(f"K{width * 8} .kkey, .kring, .krypted and .gcypher verified in both directions")
