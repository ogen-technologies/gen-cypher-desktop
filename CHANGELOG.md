# Changelog

## 1.0.0 — first public release

Gen-Cypher Desktop is a local file encryption and viewing application for **Ubuntu 26.04 x86-64**. Its interface is in French. Application code is licensed under GPL-3.0-or-later, with the gen-cypher Rust core included under ISC.

### What you can do

- Distinguish locked keyrings by icon, protection type and public code. After a TPM authorization, the desktop checks whether the running session has the new rights and explains when to sign out.
- Create 32-byte and 64-byte XGEN v7 keys, protect them with TPM 2.0 or a Linux keyring, and export a password-protected key or keyring.
- Work with temporary and classified files in the Atelier. Assign one to eight keys per batch and override the selection per file. Every selected key is mandatory. Encrypted profiles retain associations for filtering by key.
- Identify each file’s keys automatically inside one unlocked keyring. Change keyrings without losing file selection. The Atelier offers backup and recovery checks. A native confirmation lists the exact key choices before replacing originals.
- Choose a destination explicitly. Replacement requires checked backups for every key and native confirmation. Test a portable backup in an isolated session without importing it into the active keyring.
- Check the full batch before processing any documents. Changing the selected files or assigned keys resets the destination. Review per-file outcomes and repair interrupted encryptions from the local encrypted profile without duplicating copies you have already classified. Restore a copy or temporarily view supported text, images, PDFs, audio and video.
- Lock from native dialogs, a running job or the viewer. Five minutes without user input also locks the session during playback and file processing. Temporary keys disappear at lock. If the engine stops responding to a lock request, the desktop ends the engine session and reports the failure.
- Organize files into groups in a separate encrypted profile. A native pattern and a desktop secret protect the catalog. A profile backup contains references only. Back up files and keys separately.
- Check the title-bar indicator for direct network isolation and its limits. Local desktop services and mounted filesystems remain separate trust boundaries.

### Install and recover

Download `gen-cypher-desktop_1.0.0_amd64.deb` and `SHA256SUMS`. Verify their origin independently. In the download directory, run the following command.

```sh
grep -E '^[0-9a-f]{64}  gen-cypher-desktop_1\.0\.0_amd64\.deb$' SHA256SUMS | sha256sum --check - &&
  sudo apt install ./gen-cypher-desktop_1.0.0_amd64.deb
```

Start **Gen-Cypher Desktop** from the applications menu. Check the version with `gen-cypher-desktop --version`. The corresponding source is `gen-cypher-desktop-1.0.0.tar.gz`. See `README.fr.md` for the French guide and `SUPPORT.md` for recovery.

**Avant de remplacer les originaux**, exporter les clés, verrouiller l’application et tester la restauration d’une copie dans une session temporaire. Ni le schéma ni le mot de passe ne peuvent être réinitialisés par un service distant.

### Upgrading from a previous build

The new package and command are both `gen-cypher-desktop`. Close the old application before installing. APT may offer to remove the previous package. New encrypted files end in `.gcypher`. Existing `.krypted` files open directly and restore with their original names. No re-encryption is needed.

On upgrade, the application reuses the previous data directory if the new one is absent. It keeps existing keyrings, profiles and desktop factors in place. If both directories exist, read `SUPPORT.md` before modifying either one.

Single-key files, keyrings and portable key exports retain their formats. New multi-key files use v2. Earlier builds cannot open these files, local profiles with pending recovery records or profiles and snapshots containing new key associations. Back up profiles before upgrading. Keep your original TPM or desktop secret collection available. The app now refuses local catalogs with shared permissions, multiple hard links or a different owner. Use private files with mode `0600` in the `0700` application directory. Portable exports retain their existing import behavior.

This release checks capacity before creating a keyring, honors cancellation during long file indexing, and identifies the key by size and public ID during removal. The build verifies the source archive, Debian package, checksums and dependency inventory offline after dependencies have been installed.

### Scope and limits

Temporary viewing requires Landlock ABI 8 and compatible codecs. Linux keyrings and profiles require a persistent Secret Service collection. The test suite covers simulated TPM operations, synthetic files, Linux keyrings, desktop UI and recovery. Hardware access, Wayland behavior and available codecs depend on the host. There is no independent security audit included with this release. Keep a verified backup before working with important data.

## 0.2.1 — direct network isolation

- Replace the fixed offline caption with a native indicator and accessible details in the title bar and security page. The browser preview stays neutral.
- Install a synchronized seccomp policy before GTK, WebKit and the engine start. Check actual socket refusals, inherited descriptors, WebKit coverage and viewer readiness without network requests.
- Keep the desktop under `no_new_privs`. Explicitly confirmed TPM enrollment now needs the systemd user manager and polkit. The indicator reports partial coverage while the external request runs.
- Add native and browser tests for changing protection states, filter inheritance and incomplete coverage. Existing file, keyring and profile formats are unchanged.

## 0.2.0 — encrypted library and Linux keyrings

- Save an imported selection in groups, search within a profile, move or remove multiple references, preview encrypted files with the active key and load a selection into the file workspace.
- Protect each local index with a native 4 × 4 pattern and a separate Secret Service factor. Profile names are hidden when locked. **Ctrl+4** opens the library. **Ctrl+L** locks the profile and keyring together.
- Export a password-protected `.kprofile` snapshot. Restoring it creates a fresh profile with detached references. File contents and keys require their own backups.
- Distinguish TPM permission errors from missing, hidden or busy devices. On compatible Ubuntu systems the user may request permission through polkit. Existing TPM keyrings keep their original binding.
- Add Linux keyrings protected by a passphrase and a dedicated Secret Service factor. Linux keyrings and profiles require a persistent desktop secret collection. Portable key exports and encrypted files remain compatible with 0.1.1.
- Add libsecret to the build, update the package and exercise profile recovery with a disposable GNOME Keyring and session bus.

## 0.1.1

### Keys and interface

- Choose 32-byte or 64-byte XGEN v7 file keys at creation. The default remains 64 bytes. Mixed keyrings support local storage and portable recovery.
- Recognize keys using a stable illustration, byte length, bit length, public identifier and backup status. The selected key exposes its full identifier.
- The native GTK title bar integrates the existing shield, navigation, lock and window controls. The viewer and password dialogs use matching decorations.
- The replacement dialog offers **Exporter d’abord** by default for a key without a verified backup. Finishing that export does not start replacement.

### Reliability and distribution

- Verify the viewer sandbox before sending plaintext, report Landlock support, and make lock requests independent of password buffer allocation.
- Recheck source identity and permissions, prevent accidental replacement of key backups, and detect unexpected on-disk changes to a catalog. File names occupy a single entry in confirmations.
- Update dependency lockfiles and include tests for both key sizes, portable interchange with 0.1.0, native controls, isolated viewing and backup-first behavior.
- Align the project and Debian package names while preserving the original user data directory.
- Include the ISC Rust library snapshot and its documented Vault extension. Public UI components build without the private gen-uix kit.

**Upgrade note** — Version 0.1.0 can read 64-byte-only portable exports and corresponding files. Keep a separate verified backup before adding a 32-byte key. Read [SUPPORT.md](SUPPORT.md).

## 0.1.0 — local baseline

Initial Linux application with 64-byte XGEN file keys, local TPM-protected keyrings, temporary sessions, password-protected portable backups, file replacement, restoration and a memory-based viewer.
