# Changelog

## 2.2.1 — Hidden previews and pattern resume

- Open every preview behind a cover. Choose **Dévoiler** to view the document or start playback, and **Masquer** to hide it. The viewer hides again on focus loss. **Copier tout** works on text and permitted PDF text while hidden. Clipboard history can retain plaintext.
- Review each keyring by name and code under **Gérer la reprise**. A full lock explains its cause within the Atelier, leaving the controls available. Direct copy controls follow clipboard ownership.
- Open the local profile and choose **Ouvrir avec reprise** for every local keyring, or authorize an open keyring from the Atelier. After five minutes without input, eligible sessions can resume using the original local profile pattern. A temporary or strict-mode keyring keeps full locking active.
- Close an idle viewer before suspension. Explain full locks in the app until the message is dismissed or the user continues.
- Show the inactivity policy and a manual pause in the Atelier. Ask for the keyring password in the current workflow after resume. Cancelling leaves the operation unexecuted.
- Enforce an independent inactivity deadline in Rust, validate the empty suspended state and fix double destruction when dismissing a native chooser. Add a read-only Ubuntu security update check for maintainers.
- Keep temporary file references and key assignments across a pause. Require renewed password confirmation for key exports and removal from a resumed keyring. Full lock, exit, three failed patterns and time limits revoke resume access.
- Strengthen shutdown handling for the shell, engine, viewer and clipboard. Existing catalogs and backups remain compatible.

Download `gen-cypher-desktop_2.2.1_amd64.deb` and `SHA256SUMS`. Verify their origin independently. In the download directory, run the following command.

```sh
grep -E '^[0-9a-f]{64}  gen-cypher-desktop_2\.2\.1_amd64\.deb$' SHA256SUMS | sha256sum --check - &&
  sudo apt install ./gen-cypher-desktop_2.2.1_amd64.deb
```

Start **Gen-Cypher Desktop** from the applications menu. Check the version with `gen-cypher-desktop --version`. The corresponding source is `gen-cypher-desktop-2.2.1.tar.gz`. The source archive and Debian package include illustrated guides in `docs/GUIDE.md` and `docs/GUIDE.fr.md`. See `SUPPORT.md` for recovery.

**Avant de remplacer les originaux**, sauvegarder chaque trousseau concerné, vérifier ses clés avec **Tester ma sauvegarde**, puis tester la restauration d’une copie dans une nouvelle session temporaire. Ni le schéma ni le mot de passe ne peuvent être réinitialisés par un service distant.

## 2.2.0 — Multiple open keyrings and direct text copy

- Unlock multiple Linux and TPM keyrings alongside a temporary session. In the Atelier, combine up to eight distinct keys per file across all open keyrings. **Every chosen key is required.** Keep independent backups of every contributing keyring.
- Select an open keyring for creation, import, editing and export. Each `.kring` backup still contains one keyring. A key present in several open keyrings appears once in the Atelier with its available sources.
- Lock one keyring without dropping the file selection. If its keys are no longer available, affected encryption choices are cleared together. Ctrl + L locks the entire workspace.
- Copy UTF-8 text or extract permitted PDF text from a file row after native confirmation. Encrypted files are fully authenticated in memory. An isolated owner offers text for up to 30 seconds. Other apps and clipboard histories can retain copies.
- Existing files, keyrings and profiles retain their formats. Saved file associations identify keys by fingerprint and resolve their available locations when you open keyrings.

Download `gen-cypher-desktop_2.2.0_amd64.deb` and `SHA256SUMS`. Verify their origin independently. In the download directory, run the following command.

```sh
grep -E '^[0-9a-f]{64}  gen-cypher-desktop_2\.2\.0_amd64\.deb$' SHA256SUMS | sha256sum --check - &&
  sudo apt install ./gen-cypher-desktop_2.2.0_amd64.deb
```

Start **Gen-Cypher Desktop** from the applications menu. Check the version with `gen-cypher-desktop --version`. The corresponding source is `gen-cypher-desktop-2.2.0.tar.gz`. The source archive and Debian package include illustrated guides in `docs/GUIDE.md` and `docs/GUIDE.fr.md`. See `SUPPORT.md` for recovery.

**Avant de remplacer les originaux**, sauvegarder chaque trousseau concerné, vérifier ses clés avec **Tester ma sauvegarde**, puis tester la restauration d’une copie dans une nouvelle session temporaire. Ni le schéma ni le mot de passe ne peuvent être réinitialisés par un service distant.

## 2.1.1 — Keyring removal, backup checks and Atelier layout

- Remove an open keyring after verifying backups for all its keys. To remove an inaccessible keyring, check its provider and retype the public code in the native dialog. **Locked removal cannot verify backups. Losing a required key can permanently prevent access.**
- Local keyrings remember up to two verified locations per key in an encrypted index and automatically check the export bytes at unlock. No export password is retained. Open the relevant keyring and test a pre-existing backup once to enable this feature. Temporary sessions retain evidence only in memory.
- Custom groups appear below **Tous les fichiers**. The batch key list uses the available height above the destination controls. Names of locked keyrings remain private.
- Existing encrypted files, keyrings and portable backups retain their formats.

Download `gen-cypher-desktop_2.1.1_amd64.deb` and `SHA256SUMS`. Verify their origin independently. In the download directory, run the following command.

```sh
grep -E '^[0-9a-f]{64}  gen-cypher-desktop_2\.1\.1_amd64\.deb$' SHA256SUMS | sha256sum --check - &&
  sudo apt install ./gen-cypher-desktop_2.1.1_amd64.deb
```

Start **Gen-Cypher Desktop** from the applications menu. Check the version with `gen-cypher-desktop --version`. The corresponding source is `gen-cypher-desktop-2.1.1.tar.gz`. See `README.fr.md` for the French guide and `SUPPORT.md` for recovery.

**Avant de remplacer les originaux**, exporter les clés, verrouiller l’application et tester la restauration d’une copie dans une session temporaire. Ni le schéma ni le mot de passe ne peuvent être réinitialisés par un service distant.

## 2.1.0 — Gen-Cypher Desktop for Ubuntu

Gen-Cypher Desktop encrypts files locally, organizes them in encrypted profiles and opens supported documents and media in memory. This release targets Ubuntu 26.04 on x86-64. The interface is in French.

### Working with your files

- Create 32-byte or 64-byte XGEN v7 keys. Choose one to eight keys per file and override the batch selection for individual files. **Every selected key is required to decrypt that file.**
- Keep keys in a Linux or TPM-backed keyring, or start a temporary session. Update an existing `.kring` backup and test recovery without changing the open keyring.
- Group files in the Atelier, filter them by key and reconnect moved files. A pattern-protected `.kprofile` snapshot contains the index. Back up encrypted files and keys separately.
- Preview text, images, PDFs, audio and video in memory. Copying text sends it to the system clipboard. Other applications and clipboard managers can retain it.

### Before replacing originals

Start with an encrypted copy and test recovery in a fresh session. Replacement requires verified backups for all selected keys in the active session. The engine checks the encrypted output before removing each original. File names remain visible. Deletion cannot guarantee physical erasure.

Locking clears temporary keys and cancels pending operations. The engine rechecks authorization after credential entry and before publishing an export or changing a profile. Locking cannot undo a completed filesystem operation. After an interruption, keep both versions and check recovery in the profile.

### Upgrading

Close earlier builds before installation. Existing `.krypted` and `.gcypher` files, keyrings and profile backups retain their formats. Earlier password-protected profile exports still require their original password. This version includes the lock and cancellation fixes from the preceding development builds. No independent security assessment is included.

### Install

Download `gen-cypher-desktop_2.1.0_amd64.deb` and `SHA256SUMS`. Verify their origin independently. In the download directory, run the following command.

```sh
grep -E '^[0-9a-f]{64}  gen-cypher-desktop_2\.1\.0_amd64\.deb$' SHA256SUMS | sha256sum --check - &&
  sudo apt install ./gen-cypher-desktop_2.1.0_amd64.deb
```

Start **Gen-Cypher Desktop** from the applications menu. Check the version with `gen-cypher-desktop --version`. The corresponding source is `gen-cypher-desktop-2.1.0.tar.gz`. See `README.fr.md` for the French guide and `SUPPORT.md` for recovery.

**Avant de remplacer les originaux**, exporter les clés, verrouiller l’application et tester la restauration d’une copie dans une session temporaire. Ni le schéma ni le mot de passe ne peuvent être réinitialisés par un service distant.
