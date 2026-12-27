<p align="center"><img src="ui/logo.svg" alt="" width="72" height="76"></p>
<h1 align="center">Gen-Cypher Desktop</h1>
<p align="center">Local file encryption and temporary viewing for Linux</p>
<p align="center"><a href="README.fr.md"><b>Guide en français</b></a> · <a href="docs/BUILD.md">Build</a> · <a href="SUPPORT.md">Recovery</a> · <a href="SECURITY.md">Security</a> · <a href="CHANGELOG.md">Changes</a></p>

Gen-Cypher Desktop lets you encrypt a selection of files, keep keys in separate password-protected keyrings, and read encrypted documents or media without asking the app to save a decrypted copy. It works offline. The interface is in French.

![Gen-Cypher Desktop on Linux with its native title bar and file controls](docs/images/desktop.png)

**v1.0.0 · Ubuntu 26.04 x86-64 · GPL-3.0-or-later**

Keep the originals until you have tested recovery on a separate copy. Gen-Cypher Desktop and its XGEN integration have no independent security assessment included with this release.

## Install v1.0.0

From the repository’s **Releases** page, download `gen-cypher-desktop_1.0.0_amd64.deb` and `SHA256SUMS` into the same empty folder. Verify the publisher and checksum list independently. A matching checksum detects a changed download but cannot authenticate the publisher. From that folder, run the following command. Installation requires administrator approval.

```sh
grep -E '^[0-9a-f]{64}  gen-cypher-desktop_1\.0\.0_amd64\.deb$' SHA256SUMS | sha256sum --check - &&
  sudo apt install ./gen-cypher-desktop_1.0.0_amd64.deb
```

Open **Gen-Cypher Desktop** from the application menu. Run `gen-cypher-desktop --version` to confirm the installed version. For upgrades and recovery, see [Support](SUPPORT.md).

**Upgrading an earlier installation** — Exit the application and verify your backups before installing. APT may offer to remove the previous package. Gen-Cypher Desktop opens existing `.krypted` files and saves new encrypted files as `.gcypher`. No conversion is needed. See [the upgrade instructions](SUPPORT.md) if you have more than one data directory.

## Build and launch

Follow the [Linux prerequisites](docs/BUILD.md) and run these commands from the source directory as an ordinary user.

```sh
npm ci --ignore-scripts
npm run release
(cd release && sha256sum --check SHA256SUMS)
./release/bin/gen-cypher-desktop
```

For desktop integration, install the locally built package with `sudo apt install ./release/gen-cypher-desktop_1.0.0_amd64.deb`. Start **Gen-Cypher Desktop** from the application menu. Keep the launcher beside `gen-cypher-desktop-bin` when running without installation.

For persistent keyrings, choose **TPM 2.0** or **Linux**. Linux keyrings and library profiles require a persistent Secret Service collection in your graphical session. Temporary sessions and portable exports work independently of both. Viewing requires a kernel with Landlock ABI 8 and the local media libraries. See **Sécurité** for diagnostics.

## Check network isolation

Hover over the title-bar indicator or activate it for details. The **Sécurité** page shows the same checks. **Traitement local** is neutral while checking or previewing the web UI. **Réseau isolé** means the application tree has verified restrictions on direct IP socket creation. **Isolation partielle** indicates incomplete coverage or a possible remaining access path. **Isolation indisponible** signals a failed protection or an unavailable engine.

Gen-Cypher Desktop checks its own processes without contacting any host. Local IPC, desktop services, mounted storage and applications outside this process tree have separate trust boundaries. See [security limits](SECURITY.md) and [implementation details](docs/ARCHITECTURE.md).

## Try a round trip

1. Open **Trousseaux**. Create a local keyring or start a **Session temporaire**. Choose **Créer une clé**, give it a name and select **32 octets** or **64 octets**.
2. **Exporter** saves one key as a password-protected `.kkey`. **Exporter le trousseau** saves a `.kring` snapshot. Use a long, unique passphrase. Store a separate copy of the export and keep its passphrase apart.
3. In **Fichiers → Chiffrer**, pick a disposable file and choose **Enregistrer ailleurs**. The default **Remplacer les originaux** removes each source name after verifying and publishing its encrypted copy. If the key has no verified backup, **Exporter d’abord** offers to save it first. You must then start encryption again. Each file commits independently.
4. Lock with **Ctrl+L**, then import the backup into a temporary session. In **Déchiffrer**, select the `.gcypher` file. **Consulter** opens a temporary viewer. **Enregistrer une copie** writes plaintext to a new file. Compare that copy with the original.
5. Export again whenever you add keys. Locking, quitting or five minutes of inactivity can discard the only copy of an unsaved temporary key. There is no password reset or recovery key held by a service.

## Keep an encrypted library

- Use **Fichiers → Organiser** to save selected references into a group. Create a profile and confirm a pattern of 8 to 16 distinct points on the native 4 × 4 grid. The profile also needs a random secret stored by the desktop. Choose a long, unpredictable pattern and remember the short profile code. Locking hides profile names.
- Open **Bibliothèque** with **Ctrl+4** to search, regroup or load files. Changes are saved automatically. Opening a profile gives access to the catalog. Viewing encrypted contents still requires the matching file key. Grouping a plaintext file leaves it in plaintext.
- **Sauvegarder** exports a password-protected `.kprofile` snapshot of groups, names, sizes and encryption status. Back up files and keys separately. **Restaurer** creates a fresh profile with a new pattern. Reconnect trusted files explicitly with **Relier par nom** or **Relier**. See [recovery instructions](SUPPORT.md).
- **Ctrl+L** closes the profile, keyring and viewer and clears the working selection. Export temporary keys first.

![An open library with groups and sample files](docs/images/library.png)

## Keys and compatibility

| File key | Creating and recovering it |
| --- | --- |
| 32 bytes / 256 bits | Requires Gen-Cypher Desktop 0.1.1 or later, including for any keyring containing such a key |
| 64 bytes / 512 bits | Default. Files and portable backups containing only these keys work with 0.1.0 |

Both sizes use XGEN v7 and can coexist in one keyring. Key length alone does not quantify security. Select the matching key using its full public identifier. The illustration, short label and color help you recognize it. Renaming a key preserves its identity.

![Example keyring in the browser fixture using synthetic identifiers](docs/images/keys.png)

**Upgrading from 0.1.0** — Before adding a 32-byte key, verify a separate export of your 64-byte keys. An older installation cannot open a mixed keyring. See [migration and troubleshooting](SUPPORT.md).

## What stays local

- The Rust engine calls the [included gen-cypher 7.0.0 core](vendor/gen-cypher/README.md). XGEN protects files and catalogs. Vault seals individual keys internally with XChaCha20-Poly1305. Argon2id derives password material.
- The GTK window embeds a bundled Vue interface. Password and pattern dialogs, file selection and replacement confirmations are native. The web view receives file names, unlocked profile and group names, and public key information. The dedicated viewer handles decrypted content.
- Text, images, PDFs and supported GStreamer audio/video can be viewed temporarily. Other formats can still be encrypted and restored. File names and approximate sizes remain visible. Review [security boundaries](SECURITY.md) before relying on temporary viewing, local storage or replacement.

## Project

[Architecture and formats](docs/ARCHITECTURE.md) · [Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Maintainer checklist](docs/RELEASING.md)

Gen-Cypher Desktop is free software under the [GNU GPL version 3 or later](LICENSE), distributed without warranty. The bundled Rust core, fonts, icons and other components retain their [respective licenses](THIRD_PARTY.md).
