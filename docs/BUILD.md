# Building and testing Gen-Cypher Desktop

[Home](../README.md) · [User guide](GUIDE.md) · [Guide en français](GUIDE.fr.md) · [Release checklist](RELEASING.md)

## Linux prerequisites

The target for the desktop package is Ubuntu 26.04 on x86-64. Use stable Rust with Cargo, rustfmt and Clippy (edition 2024, tested with Rust 1.98), Node.js 22.12 or newer (tested with Node 24), npm and Python 3.11 or newer. The desktop CI job uses Rust 1.98.0. Use a user account for project commands. The commands below for system dependencies require administrator access.

```sh
sudo apt update
sudo apt install build-essential pkg-config dpkg-dev git python3 desktop-file-utils \
  libgtk-4-dev libwebkitgtk-6.0-dev libgstreamer1.0-dev \
  libgstreamer-plugins-base1.0-dev libpoppler-glib-dev \
  libtss2-dev libsecret-1-dev gnome-keyring libseccomp-dev librsvg2-common pkexec adduser \
  gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-libav
```

Install [Rust](https://rustup.rs/) and [Node.js](https://nodejs.org/en/download) if necessary. Check `rustc --version`, `cargo --version`, `node --version` and `npm --version`. The desktop uses GTK 4.12 or newer, WebKitGTK 6.0, a session bus and the distribution's TPM device libraries. A working TPM is optional for building, testing with the simulator, Linux keyrings, library profiles and temporary sessions. Opening an existing TPM keyring requires its original device.

Linux keyrings and profiles require an unlocked, persistent default collection exposed through Secret Service on the session bus. GNOME Keyring supplies this in the tested setup. The optional TPM access button uses a running systemd user manager with `systemd-run`, `pkexec`, a graphical polkit agent and Ubuntu's `adduser`. It applies only to devices writable by group `tss`. See [account permissions and troubleshooting](../SUPPORT.md).

Linux needs `openat2`. The viewer checks [Landlock ABI 8](https://docs.kernel.org/userspace-api/landlock.html) and thread synchronization at runtime. The desktop test needs that support on the running host, even inside a container. Do not disable sandboxing for an unsupported kernel. A filesystem with `O_TMPFILE` support is needed for writing restored copies.

## From a fresh checkout

To build and open the desktop window, run `npm ci --ignore-scripts` followed by `npm run desktop`. Use `./scripts/gen-cypher-desktop` to reopen that build. The desktop launcher requires a graphical session.

To produce the installable package and the corresponding source archive from a fresh checkout, use the following commands.

```sh
npm ci --ignore-scripts
npm run release
(cd release && sha256sum --check SHA256SUMS)
./release/bin/gen-cypher-desktop
```

Dependencies come from the npm and Cargo registries on the initial build. The gen-cypher sources live in [vendor/gen-cypher](../vendor/gen-cypher/README.md). No private packages, home-directory paths or access tokens are required. The application runs offline once installed.

| Command | Result |
| --- | --- |
| `npm run build` | Vue type checking, Vite bundle, then an immutable `dist/gen-cypher-desktop.html` with a hash-based content security policy |
| `npm run desktop` | Build the frontend and release binary, then launch through the swap-aware wrapper |
| `npm run dev` | Loopback Vite server for interface development with no engine or real secrets |
| `npm run deb` | Debian package, local launcher and binary in `release/bin/`, license notices and checksums |
| `npm run source` | Allowlisted source archive with normalized file attributes and checksums |
| `npm run release` | Both builds, offline verification and preparation of `release/github-v2.2.1/`. No publication or installation. |
| `npm run verify:release` | Recheck the existing public files against the working tree and build products without replacing them. |

The checker compares the versions, licenses, source allowlist, local documentation links, desktop entry, archive and package contents, launcher, installed binary version and both checksum lists. It also checks for common private paths and credential patterns. Review changes manually. The checker cannot establish provenance or detect every secret. See the [maintainer checklist](RELEASING.md) for the upload set and signing steps.

Run the frontend build before invoking Cargo directly. Rust embeds the resulting HTML and the logo. Use the default `target/` directory for packaging. If you change frontend files, rebuild before testing the desktop. To remove an installed package, use `sudo apt remove gen-cypher-desktop`. User profiles and keyrings live outside the package. Verify your recovery copies before any OS change.

## Test matrix

On Ubuntu amd64, refresh the local package indexes with `sudo apt update` and run `npm run audit:ubuntu` as your normal user. This optional host check requires `python3-apt` and reads the local Ubuntu security indexes for installed packages, including indirect libraries. Exit 1 means security updates are available. Exit 2 means the check is incomplete, including a missing primary index or a signed release file older than seven days. Exit 0 only covers versions visible in those indexes. Third-party repositories, source dependencies and Ubuntu Pro feeds require separate review. Apply the system updates and restart affected applications before testing real data.

Install the extra test dependencies on an appropriate desktop test host.

```sh
sudo apt install libtpms0 libtss2-tcti-libtpms0t64 xvfb xauth xdotool x11-utils weston \
  dbus-daemon openbox python3-pil python3-cairo python3-gi gir1.2-gtk-4.0 ffmpeg
npx --no-install playwright install chromium
```

After `npm run release`, run the following from the project root.

```sh
(cd vendor/gen-cypher && sha256sum --check SHA256SUMS)
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --release --locked -- --include-ignored
npm test
npm audit
```

- **Rust** covers both XGEN lengths, all set sizes from one to eight, missing and substituted keys, modified headers, 256 lookups in a 1,024-key fixture, malformed metadata, authenticated random access, cancellations, safe replacement, backup evidence, failed imports, mixed keyrings, stale writes and simulated interruptions before and after publication. Recovery tests cover an unsaved catalog update, a damaged copy, a previously classified output and a reserved slot in a nearly full profile. Keyring backup tests cover recovery of both key sizes after an update, wrong passwords, missing keys, changed or linked files and rollback after an exchange. Storage tests simulate a full volume, cancellation and a changed destination at publication. Projection tests cover nested metadata and per-file errors. The otherwise ignored `device_roundtrip` starts a separate test process with disposable libtpms state. Production uses `/dev/tpmrm0`. Test with sufficient free memory for concurrent 256 MiB derivations or append `--test-threads=1` after `--include-ignored`.
- **Network controls** run in a disposable copy of the Rust test binary, covering pre-existing threads and an executed child. Desktop tests observe the filtered WebKit processes and check green, amber with an unconnected inherited UDP socket, and red when the engine cannot start. Browser tests exercise the keyboard, neutral fallback and loss of evidence.
- **Embedded resources** tests recompute the CSP hashes over the delivered script and stylesheet, check the resource allowlist and check native permission and navigation settings.
- **Chromium** checks the bundled page, badge previews, keyboard flows, double clicks, single-use replacement choices, batch overrides, multi-keyring selection, duplicate sources, direct clipboard intents and recognition after a partial lock, profile selection and locking, mixed drag-and-drop, cancellation, export review, keys sharing a color, visible actions during a backup check, the mode after a replacement, key filters and layouts from 320 to 1,440 pixels wide. Use `npm run test:ui` for this subset. To use a local Chromium binary, set `PLAYWRIGHT_CHROMIUM_EXECUTABLE`.
- **Session resume** uses disposable local profiles and keyrings. The GTK test covers a manual pause, pattern resume, cancellation and password confirmation before export, chooser dismissal and full lock during a native prompt. Run `GCD_TEST_IDLE=1 npm test` for five minutes of real inactivity. Release tags and manual CI runs enable this check. A separate engine receives no activity signal and must fully lock while the eligible GTK workspace suspends. The engine tests separately cover absolute and idle deadlines, stale operations, mixed approvals, renewed passwords, changed catalogs and three failed patterns.
- **Secret Service** uses an isolated D-Bus session, a disposable GNOME Keyring daemon and synthetic credentials. It covers mixed-keyring encryption and restoration, partial locks, duplicate keys, Linux keyrings, private key colors across restart, profile boundaries, pattern changes, tampering, relinking, encrypted key associations, one-use plans, late cancellation, changed inputs and recovery of mixed single-key and multi-key batches. It requests a lock during keyring export, profile export, pattern rotation and open-profile removal, then checks the files and reopens the original profile. It also fills a 256-file selection and requests a lock while encrypting and restoring. The suite needs `gnome-keyring-daemon` and the release executable. It never requests a system group change.
- **Dock integration** checks the actual Wayland `xdg_toplevel.set_app_id` against the desktop filename in a private, headless compositor. The test uses Weston in CI or GNOME Shell if Weston is absent. It skips if neither compositor is installed. On X11, the GTK tests inspect `WM_CLASS` on both the main window and the viewer. Test pinning and relaunching on the target desktop as well.
- **Inactivity** runs with production timers using `GCD_TEST_IDLE=1 npm test`. Use `GCD_TEST_IDLE=viewer npm test` to leave a revealed encrypted text preview open for five minutes and verify that it closes before pattern resume. Both modes also run a separate engine without GTK input.
- **Viewer clipboard** uses a private Xvfb display with two GTK clients, a synthetic UTF-8 text and a two-page PDF. It exercises native confirmation from a row, revocation on lock, direct copies of plaintext, encrypted text and PDF text, late source changes, rejection of damaged contents, selection without publishing PRIMARY, the toolbar, keyboard shortcuts, the real 30-second timeout, explicit withdrawal, lock and preservation of a newer clipboard owner. Never point this fixture at a personal desktop.
- **GTK and WebKitGTK** use an isolated Xvfb display, D-Bus session and temporary home. The desktop harness checks keyboard, mouse and drag pattern entry, group assignment by pointer across a restart, native locked-profile removal with cancellation and lock, native export and restore patterns, the key backup prompt, encrypted export, cancellation and confirmation of an existing keyring backup update, import, locking inside a confirmation and a picker, the viewer heartbeat, synthetic media and restored bytes. It also stops its own disposable engine to test the lock timeout and loss of network evidence. With Openbox present, it checks window movement and controls. This suite is skipped if the release binary, GNOME Keyring daemon or Xvfb is absent. Inspect the result and `target/visual/`. The desktop tests require an X11-capable toolkit. A real Wayland session needs a separate manual pass.
- **Compatibility** checks 64-byte keys with `target/compat/0.1.0` and 32-byte keys with `target/compat/0.1.1` when those trusted Linux executables are present. A trusted `target/compat/0.2.1` or `target/compat/before-rename` executable also exercises both key sizes and creates a Linux keyring and profile for the current engine to reopen after restart. An optional `target/compat/before-atelier` binary checks single-key interoperability immediately before the introduction of multi-key files. The fixture exchanges single-key encrypted files and portable key backups in both directions. Use only binaries you built and verified yourself. With a trusted `target/compat/1.4.0`, the current engine updates a backup created by that version and both versions recover the original 32-byte key and the additional 64-byte key in fresh sessions. Previous executables are excluded from the source distribution.
- **Dependencies** can also be checked with `cargo install cargo-audit --version 0.23.0 --locked` and `cargo audit --deny warnings`. Review findings and maintain the lockfiles alongside any fixes.

The CI workflow runs the full desktop suite under Xvfb after packaging, along with browser, embedded resource, simulated TPM, Secret Service and dependency checks. Missing trusted historical binaries produce named skips. A runner without Landlock ABI 8 cannot pass the viewer tests. Test a physical TPM, GNOME dock pinning and clipboard behavior on a full Wayland desktop manually. See [RELEASING.md](RELEASING.md).

## Update guide screenshots

For documentation changes, run `npm run verify:docs` at the repository root with Node.js, Python 3.11+ and Bash. This checks local links, heading anchors, published screenshots, version references and installation commands without building the desktop or contacting GitHub. It does not check remote URLs.

After building the desktop, run `npm test` with the test dependencies above. Check that the GTK and Chromium tests passed and the files in `target/visual/` came from the current run. The native tests use a disposable display. The browser tests render the bundled interface with fictional data, including the keyring shared across the guide. The security indicators in those examples describe test scenarios.

| Test output in `target/visual/` | Guide image in `docs/images/` |
| --- | --- |
| `gtk.png` | `desktop.png` |
| `session-opening.png`, `suspended.png`, `viewer-masked.png` | Same file names |
| `gtk-create.png` | `create-key.png` |
| `backup.png` | `keys.png` |
| `selection-text.png` | `viewer.png` |
| `copy-confirm.png` | `copy-confirm.png` (native confirmation on the private display) |
| `multi-rings.png`, `open-rings.png`, `key-sources.png`, `file-keys.png` | Same file names for the README overview, keyring manager, search and file details |
| `colors.png`, `rings.png`, `profiles.png`, `profile-removal.png`, `group-drag.png`, `profile-export.png` | Same file names |
| `library.png`, `organize.png`, `decrypt.png`, `recovery.png` | Same file names |

Review the images for legibility and private information. The two additional fixtures `workshop-backup.png` and `workshop-complete.png` show the 1152 × 703 content area under native navigation. Never record a real pattern or publish personal screenshots. Copy only the examples that need updating. For a new image, update both languages and the shared `guides` list in `scripts/source-release.sh`. Run `bash scripts/source-release.sh --list-guides` to see which guides and images ship in both archives. Run `npm run release` and `npm run verify:release` again so the installed documentation, source archive and checksums match.
