"""Read-only Ubuntu security update check for the host, including indirect libraries.

Run with /usr/bin/python3 -I after refreshing the local APT indexes. No network
requests, application data, package installation or elevated privileges.
"""

from pathlib import Path
import subprocess
import sys
import time


def check_indexes():
    from platform import freedesktop_os_release

    release = freedesktop_os_release()
    if release.get("ID") != "ubuntu" or not release.get("VERSION_CODENAME"):
        raise ValueError("Ce contrôle nécessite Ubuntu et ses index de sécurité.")
    pocket = release["VERSION_CODENAME"] + "-security"
    entries = subprocess.check_output(
        ["/usr/bin/apt-get", "indextargets", "--format", "$(FILENAME)",
         "Identifier: Packages", "Origin: Ubuntu", f"Suite: {pocket}", "Trusted: yes"],
        text=True, timeout=30,
    )
    # A missing or obsolete index must not produce an all-clear.
    indexes = [Path(name) for name in entries.splitlines() if name]
    if not any("_main_binary-amd64_" in index.name for index in indexes):
        raise ValueError(f"Index principal {pocket} amd64 absent ou non vérifié.")
    for index in indexes:
        # Individual content files may be unchanged for weeks. Date the
        # corresponding signed release instead of the component's payload.
        prefix = index.name.partition(f"_dists_{pocket}_")[0]
        release_file = index.with_name(f"{prefix}_dists_{pocket}_InRelease")
        if not index.is_file() or not 0 <= time.time() - release_file.stat().st_mtime < 7 * 86400:
            raise ValueError("Index de sécurité absent ou ancien. Actualisez APT.")
    return pocket


def check():
    import apt
    import apt_pkg

    pocket = check_indexes()
    count = 0
    updates = []
    with apt.Cache(memonly=True) as cache:
        for package in cache:
            current = package.installed
            if current is None:
                continue
            count += 1
            for version in package.versions:
                if apt_pkg.version_compare(version.version, current.version) <= 0:
                    continue
                if any(origin.trusted and origin.origin == "Ubuntu" and origin.archive == pocket
                       for origin in version.origins):
                    updates.append((package.fullname, current.version, version.version))
                    break

    if not count:
        raise ValueError("Inventaire des paquets indisponible.")
    print(f"{count} paquets installés · {pocket} · {len(updates)} mise(s) à jour de sécurité")
    for package, installed, fixed in sorted(updates):
        print(f"  {package}   {installed} → {fixed}")
    if updates:
        print("Appliquez les mises à jour Ubuntu puis relancez le contrôle.")
    return int(bool(updates))


if __name__ == "__main__":
    try:
        sys.exit(check())
    except (ImportError, OSError, ValueError, SystemError, subprocess.SubprocessError) as error:
        print(f"Contrôle incomplet — {error}", file=sys.stderr)
        sys.exit(2)
