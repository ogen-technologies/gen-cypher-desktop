"""Verify local build products and optionally prepare a separate, offline release directory."""

import argparse
import configparser
import hashlib
import io
import json
import re
import subprocess
import tarfile
import tempfile
import tomllib
from pathlib import Path
from urllib.parse import unquote

OUT = Path("release")
APP = "gen-cypher-desktop"
TARGET = "x86_64-unknown-linux-gnu"
PRIVATE = re.compile(
    rb"\/home\/|\/tmp\/gen-cypher-desktop-|@packages\/|\/ui\/uix\/(?!\n)|-----BEGIN [^-]*PRIVATE KEY"
    rb"|github_pat_[A-Za-z0-9_]{20,}|gh[pousr]_[A-Za-z0-9]{20,}|AKIA[A-Z0-9]{16}"
)


def require(condition, reason):
    if not condition:
        raise SystemExit(f"Release check failed · {reason}")


def read(path):
    path = Path(path)
    require(path.is_file() and path.resolve() == path.absolute(), f"expected regular file {path}")
    return path.read_bytes()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def output(*args):
    return subprocess.check_output(args, text=True).strip()


def versions():
    app = json.loads(read("package.json"))
    lock = json.loads(read("package-lock.json"))
    cargo = tomllib.loads(read("Cargo.toml").decode())["package"]
    crates = tomllib.loads(read("Cargo.lock").decode())["package"]
    version = app["version"]
    require(re.fullmatch(r"\d+\.\d+\.\d+", version), "expected a numeric release version")
    for item in (app, lock, lock["packages"][""], cargo):
        require((item["name"], item["version"]) == (APP, version), "manifest or lockfile mismatch")
    require([p["version"] for p in crates if p["name"] == APP] == [version], "Cargo.lock")
    for item in (app, lock["packages"][""], cargo):
        require(item["license"] == "GPL-3.0-or-later", "application license mismatch")
    return version


def verify_tar(archive, expected):
    # Compare members in memory. Never unpack links, devices or paths from the archive.
    pending = dict(expected)
    for entry in archive:
        path = entry.name.removeprefix("./")
        if entry.isdir():
            require(path == "." or any(p.startswith(path + "/") for p in expected), path)
            continue
        require(entry.isfile() and path in pending, f"unexpected or duplicate entry {path}")
        local = pending.pop(path)
        data = read(local)
        require(entry.size == len(data) and archive.extractfile(entry).read() == data, path)
        require(not PRIVATE.search(data), f"possible private content in {path}")
        executable = local in (
            "scripts/gen-cypher-desktop",
            "release/bin/gen-cypher-desktop-bin",
        ) or local.endswith(".sh")
        require(entry.mode == (0o755 if executable else 0o644), f"file mode for {path}")
        require(entry.uid == entry.gid == 0, f"archive owner for {path}")
    require(not pending, f"missing entries {sorted(pending)}")


def verify_guides(files, version):
    docs = {name: read(name).decode() for name in files if name.endswith(".md")}
    package = f"{APP}_{version}_amd64.deb"
    archive = f"{APP}-{version}.tar.gz"
    for name in ("README.md", "README.fr.md", "docs/RELEASING.md"):
        guide = docs[name]
        debs = set(re.findall(rf"{APP}_[\d.]+_amd64\.deb", guide))
        require(debs == {package} and f"v{version}" in guide, f"outdated installation in {name}")
    checksum_pattern = package.replace(".", r"\.") + "$"
    for name in ("README.md", "README.fr.md", "CHANGELOG.md"):
        guide = docs[name]
        if name == "CHANGELOG.md":
            guide = guide.partition("\n## ")[2].partition("\n## ")[0]
        require(checksum_pattern in guide, f"outdated checksum command in {name}")
    for lang in ("", ".fr"):
        home = docs[f"README{lang}.md"]
        guide = f"docs/GUIDE{lang}.md"
        require(guide in docs and guide in home, f"missing guide {guide}")
    for name in ("docs/GUIDE.fr.md", "docs/BUILD.md", "docs/RELEASING.md"):
        paths = set(re.findall(r"release/github-v[\d.]+", docs[name]))
        require(paths == {f"release/github-v{version}"}, f"outdated release path in {name}")
    template = read(".github/ISSUE_TEMPLATE/bug.yml").decode()
    require(f"placeholder: {version}," in template, "outdated version in bug report template")
    require(archive in docs["docs/RELEASING.md"], "outdated source archive in release guide")
    images = set()
    for name, body in docs.items():
        for md, html in re.findall(r'\]\(([^)]+)\)|(?:href|src)="([^"]+)"', body):
            link = md or html
            if "://" in link:
                continue
            path, _, fragment = link.partition("#")
            local = Path(name).parent / unquote(path) if path else Path(name)
            resolved = local.resolve()
            require(resolved.is_relative_to(Path.cwd()), f"external path in {name}")
            target = str(resolved.relative_to(Path.cwd()))
            require(target in files, f"unpublished link in {name} to {link}")
            if target.startswith("docs/images/"):
                images.add(target)
            if fragment:
                # The guides use plain, unique headings for internal links.
                headings = re.findall(r"^#{1,6} (.+)$", docs.get(target, ""), re.MULTILINE)
                anchors = [re.sub(r"[^\w -]", "", h.lower()).replace(" ", "-") for h in headings]
                require(unquote(fragment) in anchors, f"missing section in {name} for {link}")
    for path in files:
        if path.startswith("docs/images/"):
            require(path in images, f"unreferenced screenshot {path}")
            require(read(path).startswith(b"\x89PNG\r\n\x1a\n"), f"invalid screenshot {path}")


def verify_source(source, root, version):
    files = output("bash", "scripts/source-release.sh", "--list").splitlines()
    with tarfile.open(source, "r:gz") as archive:
        verify_tar(archive, {f"{root}/{f}": f for f in files})
    subprocess.run(
        ["sha256sum", "--quiet", "--check", "SHA256SUMS"], cwd="vendor/gen-cypher", check=True
    )
    verify_guides(files, version)
    return files


def verify_deb(deb, version, files):
    for field, value in (("Package", APP), ("Version", version), ("Architecture", "amd64")):
        require(output("dpkg-deb", "--field", deb, field) == value, f"Debian {field}")
    desktop = "com.ogen.GenCypherDesktop.desktop"
    entry = configparser.ConfigParser(interpolation=None)
    entry.optionxform = str
    entry.read_string(read("scripts/" + desktop).decode())
    app_id = Path(desktop).stem
    for field in ("Icon", "StartupWMClass"):
        require(entry["Desktop Entry"].get(field) == app_id, f"desktop {field} mismatch")
    for field in ("Exec", "TryExec"):
        require(entry["Desktop Entry"].get(field) == f"/usr/bin/{APP}", f"desktop {field} mismatch")
    doc = f"usr/share/doc/{APP}/"
    expected = {
        "usr/bin/gen-cypher-desktop": "scripts/gen-cypher-desktop",
        "usr/lib/gen-cypher-desktop/gen-cypher-desktop": "release/bin/gen-cypher-desktop-bin",
        "usr/share/applications/" + desktop: "scripts/" + desktop,
        f"usr/share/icons/hicolor/scalable/apps/{app_id}.svg": "ui/gen-cypher.svg",
        doc + "copyright": "release/NOTICES",
        doc + "LICENSE-vue": "node_modules/vue/LICENSE",
    }
    for f in files:
        if (
            ("/" not in f and f.endswith(".md"))
            or f.startswith("docs/")
            or f.endswith("/LICENSE")
            or f in ("LICENSE", "ui/gen-cypher.svg", "vendor/gen-cypher/README.md")
        ):
            expected[doc + f] = f
    payload = subprocess.check_output(["dpkg-deb", "--fsys-tarfile", deb])
    with tarfile.open(fileobj=io.BytesIO(payload)) as archive:
        verify_tar(archive, expected)
    subprocess.run(["desktop-file-validate", "scripts/" + desktop], check=True)
    require(
        read(OUT / "bin/gen-cypher-desktop") == read("scripts/gen-cypher-desktop"), "local launcher"
    )
    require(
        read(OUT / "bin/gen-cypher-desktop-bin") == read("target/release/gen-cypher-desktop"),
        "local binary",
    )
    require(
        output("./release/bin/gen-cypher-desktop", "--version") == f"Gen-Cypher Desktop {version}",
        "binary version",
    )


def inventory(version, deb):
    # List the actual scope of each input. Lockfiles can include build-only dependencies.
    metadata = json.loads(
        output(
            "cargo",
            "metadata",
            "--locked",
            "--offline",
            "--format-version",
            "1",
            "--filter-platform",
            TARGET,
        )
    )
    crates = [
        {"name": p["name"], "version": p["version"], "license": p["license"]}
        for p in metadata["packages"]
        if p["name"] != APP
    ]
    npm = json.loads(read("package-lock.json"))["packages"]
    packages = [
        {
            "name": k.split("node_modules/")[-1],
            "version": p["version"],
            "license": p.get("license"),
            "dev": p.get("dev", False),
        }
        for k, p in sorted(npm.items())
        if k
    ]
    data = {
        "application": APP,
        "version": version,
        "target": TARGET,
        "rustCargoMetadata": sorted(crates, key=lambda p: (p["name"], p["version"])),
        "npmLockIncludingOptionalPlatforms": packages,
        "debianDepends": output("dpkg-deb", "--field", deb, "Depends"),
        "debianRecommends": output("dpkg-deb", "--field", deb, "Recommends"),
        "assets": ["DM Sans (OFL-1.1)", "Manrope (OFL-1.1)", "Lucide and Feather (ISC and MIT)"],
    }
    return (json.dumps(data, indent=2, sort_keys=True) + "\n").encode()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--prepare", action="store_true", help="prepare reviewed release assets")
    mode.add_argument("--docs", action="store_true", help="check guides without building the app")
    args = parser.parse_args()
    version = versions()
    if args.docs:
        files = output("bash", "scripts/source-release.sh", "--list").splitlines()
        verify_guides(files, version)
        images = sum(path.startswith("docs/images/") for path in files)
        print(f"Verified v{version} documentation, local links and {images} screenshots")
        return
    root = f"{APP}-{version}"
    source = OUT / f"{root}.tar.gz"
    deb = OUT / f"{APP}_{version}_amd64.deb"
    files = verify_source(source, root, version)
    verify_deb(deb, version, files)
    local = [
        source.name,
        deb.name,
        "bin/gen-cypher-desktop",
        "bin/gen-cypher-desktop-bin",
        "NOTICES",
    ]
    checks = "".join(f"{sha(read(OUT / name))}  {name}\n" for name in local)
    require(read(OUT / "SHA256SUMS") == checks.encode(), "local checksums")
    section = read("CHANGELOG.md").decode().split("\n## ")[1]
    require(section.startswith(version + " "), "missing latest changelog entry")
    body = section.partition("\n")[2].strip()
    require(deb.name in body and source.name in body, "outdated release filenames in changelog")
    notes = f"# Gen-Cypher Desktop v{version}\n\n{body}\n"
    assets = {
        deb.name: read(deb),
        source.name: read(source),
        "LICENSE": read("LICENSE"),
        "NOTICES": read(OUT / "NOTICES"),
        "DEPENDENCIES.json": inventory(version, deb),
    }
    assets["SHA256SUMS"] = "".join(
        f"{sha(data)}  {name}\n" for name, data in assets.items()
    ).encode()
    assets["RELEASE_NOTES.md"] = notes.encode()
    folder = OUT / f"github-v{version}"
    if args.prepare:
        folder.mkdir(exist_ok=True)
    require(
        folder.is_dir() and folder.resolve() == folder.absolute(), f"missing or linked {folder}"
    )
    extra = {p.name for p in folder.iterdir()} - assets.keys()
    require(not extra, f"unexpected files in {folder}, review before rebuilding {sorted(extra)}")
    if args.prepare:
        with tempfile.TemporaryDirectory(dir="target") as tmp:
            for name, data in assets.items():
                dest = Path(tmp) / name
                dest.write_bytes(data)
                dest.chmod(0o644)
                dest.replace(folder / name)
    for name, data in assets.items():
        require(read(folder / name) == data, f"release asset {name}")
    print(f"Verified {len(files)} source files and {len(assets)} release files in {folder}")


if __name__ == "__main__":
    main()
