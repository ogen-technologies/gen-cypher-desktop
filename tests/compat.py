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
    encrypted = base / ("doc.krypted" if old_first else "doc.gcypher")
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

        def run(op, paths=(), **kw):
            body = json.dumps({"action": {"op": op, **kw}, "paths": list(map(str, paths))}).encode()
            secret = password if op in ("import", "export") else b""
            client.sendall(struct.pack(">I", len(body)) + body + secret.ljust(1025, b"\x00"))
            while True:
                (size,) = struct.unpack(">I", client.recv(4, socket.MSG_WAITALL))
                result = json.loads(client.recv(size, socket.MSG_WAITALL))
                assert result["kind"] != "fatal", result
                if result["kind"] == "state":
                    assert not result["error"], result
                    return result

        try:
            run("session")
            if pos == 0:
                opts = {} if Path(binary).name == legacy else {"keyBytes": width}
                key = run("generate", name="Interop", **opts)["key"]
                run("export", [saved], id=key)
                run("export", [bundle])
                run("add", [sample])
                run("copy", [base])
            else:
                for backup in [saved, bundle]:
                    state = run("import", [backup])
                    assert state["key"] == key
                    assert len(state["ring"]["keys"]) == 1
                    if Path(binary).name != legacy:
                        assert state["ring"]["keys"][0]["bytes"] == width
                run("add", [encrypted])
                run("restore", [restored])
                name = "doc" if old_first else "doc.gcypher.restaure"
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
