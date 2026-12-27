<p align="center"><img src="ui/gen-cypher.svg" alt="" width="72" height="72"></p>
<h1 align="center">Gen-Cypher Desktop</h1>
<p align="center">Local file encryption and temporary viewing for Linux</p>
<p align="center"><a href="README.fr.md"><b>Guide en français</b></a> · <a href="docs/BUILD.md">Build</a> · <a href="SUPPORT.md">Recovery</a> · <a href="SECURITY.md">Security</a> · <a href="CHANGELOG.md">Changes</a></p>

Encrypt files, organize them in an encrypted catalog and open supported documents or media without saving a decrypted copy. Gen-Cypher Desktop uses XGEN v7 through a local Rust engine. It works offline and the interface is in French.

**v1.0.0 · Ubuntu 26.04 x86-64 · GPL-3.0-or-later**

![The Atelier with Notes de réunion.txt selected, two keys checked and Create an encrypted copy selected](docs/images/library.png)

*The screenshots use fictional data. In this example the original stays in place. Opening the encrypted copy requires both Documents and Voyages.*

Keep the originals until you have tested recovery on a separate copy. Gen-Cypher Desktop and its XGEN integration have no independent security assessment included with this release.

## Install v1.0.0

Look for `gen-cypher-desktop_1.0.0_amd64.deb` and `SHA256SUMS` in [GitHub Releases](https://github.com/ogen-technologies/gen-cypher-desktop/releases). If the package is unavailable, [build and launch from source](#build-and-launch).

Download both files from the same release into an empty folder. Verify the publisher and checksum list independently. A matching checksum detects a changed download but cannot authenticate the publisher. In that folder, run the following command. Installation requires administrator approval.

```sh
grep -E '^[0-9a-f]{64}  gen-cypher-desktop_1\.0\.0_amd64\.deb$' SHA256SUMS | sha256sum --check - &&
  sudo apt install ./gen-cypher-desktop_1.0.0_amd64.deb
```

Open **Gen-Cypher Desktop** from the application menu or run `gen-cypher-desktop` as your regular user. Run `gen-cypher-desktop --version` to confirm the installed version. [See the first launch screen](docs/images/desktop.png).

**Upgrading an earlier installation** — Exit the application and verify your backups before installing. APT may offer to remove the previous package. Gen-Cypher Desktop opens existing `.krypted` files and saves new encrypted files as `.gcypher`. No conversion is needed. See [the upgrade instructions](SUPPORT.md) if you have more than one data directory.

## Build and launch

Follow the [Linux prerequisites](docs/BUILD.md) and run these commands from the source directory as an ordinary user.

```sh
npm ci --ignore-scripts
npm run desktop
```

To reopen the same build, run `./scripts/gen-cypher-desktop`. The `npm run dev` command previews the interface without the Rust engine. To build the Debian package and source archive, follow the [release build instructions](docs/BUILD.md).

## Choose a keyring

For persistent keyrings, choose **TPM 2.0** or **Linux**. Linux keyrings and library profiles require a persistent Secret Service collection in your graphical session. Temporary sessions and portable exports work independently of both. Viewing requires a kernel with Landlock ABI 8 and the local media libraries. See **Sécurité** for diagnostics.

Each locked keyring has a colored keyring symbol, a protection type, a short public code and a status. Check the code in the native password prompt. The name stays private until unlock. Symbols can repeat. After TPM enrollment, **Reconnexion nécessaire** means you should export temporary keys, sign out of Linux and sign back in. See [TPM troubleshooting](SUPPORT.md) if access remains blocked.

![Locked Linux and TPM keyrings with synthetic public identifiers](docs/images/rings.png)

## Check network isolation

Hover over the title-bar indicator or activate it for details. The **Sécurité** page shows the same checks. **Traitement local** is neutral while checking or previewing the web UI. **Réseau isolé** means the application tree has verified restrictions on direct IP socket creation. **Isolation partielle** indicates incomplete coverage or a possible remaining access path. **Isolation indisponible** signals a failed protection or an unavailable engine.

Gen-Cypher Desktop checks its own processes without contacting any host. Local IPC, desktop services, mounted storage and applications outside this process tree have separate trust boundaries. See [security limits](SECURITY.md) and [implementation details](docs/ARCHITECTURE.md).

## Try a round trip

1. Open **Trousseaux**. Create a local keyring or choose **Ouvrir une session** under **Session temporaire**. Choose **Créer une clé**, give it a name and [select 32 or 64 bytes](docs/images/create-key.png).
2. **Exporter** saves one key as a password-protected `.kkey`. **Exporter le trousseau** saves a `.kring` snapshot. Use a long, unique passphrase. Store a separate copy of the export and keep its passphrase apart.
3. Use **Tester ma sauvegarde** with the export password. Confirm that the keys you intend to use show **Sauvegarde vérifiée** in the open keyring.
4. In **Atelier → Chiffrer**, select a disposable file and check its keys under **Clés du lot**. Choose **Créer une copie chiffrée** to keep the original. Choose the destination again if the list of files to process or their assigned keys changes.
5. Once all temporary keys are backed up, lock with **Ctrl+L**. In **Trousseaux**, use **Importer une sauvegarde** to open the export in a temporary session.
6. In **Atelier → Déchiffrer**, select the `.gcypher` file. **Consulter en mémoire** opens one file in a temporary viewer. To check recovery, choose **Restaurer une copie**, pick a private folder and compare the resulting plaintext file with the original.

Export again whenever you add keys. Locking, quitting or five minutes of inactivity can discard the only copy of an unsaved temporary key. There is no password reset or recovery key held by a service.

## Verify backups before replacement

Use **Trousseaux → Tester ma sauvegarde** to open a `.kkey` or `.kring` with its export password in an isolated in-memory keyring. The result gives the recovered count and the number matching the open keyring. No keys are added. To enable **Remplacer les originaux**, open the relevant keyring and test, import or export backups covering every required key in that session. Keep those media connected. A new session requires a fresh check. A successful test cannot guarantee future availability. **À retester** means that a previously recorded backup needs another check.

![A recovery test confirms both Documents and Voyages. Archives still needs a backup.](docs/images/keys.png)

Each attempt to replace originals or restore plaintext requires a new decision, including after a cancelled dialog. The native replacement confirmation lists the files and their keys. The engine checks the batch before processing and verifies each encrypted copy before removing its source name. File names remain visible and deletion cannot guarantee physical erasure. Each file commits independently.

**After an interruption**, reopen the profile and review [Traitement interrompu](docs/images/recovery.png) for previously classified files. Recovery verifies copies in full, preserves existing versions and keeps the group of an already classified copy. For temporary selections and plaintext restoration, inspect the destination directly. See [recovery instructions](SUPPORT.md).

## Choose keys in the Atelier

- Select one to eight keys in the unlocked keyring. **Every key selected for a file is required to open it.** Losing any one of them can make the file permanently inaccessible. Keep tested backups of all of them.
- Click a file’s colored dots to override the batch selection. **Appliquer** saves the override for this session. **Hériter du lot** returns to the common selection. An empty selection prevents encryption.
- Select encrypted files in **Déchiffrer**. Each file’s manifest is checked against the open keyring. A partial match can indicate a missing key or a damaged file. **Changer de trousseau** preserves file selection and resets key choices. Only one keyring can be open at a time.
- Use the key filter to find associated files. A profile stores the last authenticated association. A saved association speeds up matching. The engine authenticates the manifest again before use and verifies content as it reads it.

![The Atelier recognizes both keys for the selected PDF and offers in-memory viewing](docs/images/decrypt.png)

**Clés authentifiées** means the manifest passed authentication. **Contenu vérifié** means the entire content was checked. During playback only the segments read so far have been checked.

## Keep an encrypted library

- Use **Atelier → Organiser** to save selected references into a group. Create a profile and confirm a pattern of 8 to 16 distinct points on the native 4 × 4 grid. The profile also needs a random secret stored by the desktop. Choose a long, unpredictable pattern and remember the short profile code. Locking hides profile names.
- **Ctrl+4** opens profile controls inside the Atelier. Search, regroup or process saved files directly. The profile follows replacements and adds encrypted copies to the same group. Grouping a plaintext file leaves it in plaintext.
- **Sauvegarder le profil** exports a password-protected `.kprofile` snapshot of groups, names, sizes, encryption status and known key associations. Back up files and keys separately. **Restaurer** creates a fresh profile with a new pattern. Reconnect trusted files explicitly with **Relier les fichiers** or **Relier**. See [recovery instructions](SUPPORT.md).
- **Ctrl+L** closes the profile, keyring and viewer and clears the working selection. Export temporary keys first. The five-minute inactivity timer continues during playback and file processing.

![Organizing a sample PDF into a new group while leaving the file on disk](docs/images/organize.png)

## Keys and compatibility

| File key | Creating and recovering it |
| --- | --- |
| 32 bytes / 256 bits | Requires Gen-Cypher Desktop 0.1.1 or later, including for any keyring containing such a key |
| 64 bytes / 512 bits | Default. Single-key files and portable key exports limited to this size work with 0.1.0 |

Both sizes use XGEN v7 and can coexist in one keyring. Key length alone does not quantify security. Compare the full public identifier. Colors can repeat. Renaming a key preserves its identity.

**Compatibility** — Single-key files retain the v1 format. Multi-key files use v2 and reveal the number of keys. Older builds cannot read v2 files, local profiles awaiting recovery, or profiles and snapshots containing the new encrypted key associations. Keep a backup before updating a profile. Portable key export formats are unchanged.

**Upgrading from 0.1.0** — Before adding a 32-byte key, verify a separate export of your 64-byte keys. An older installation cannot open a mixed keyring. See [migration and troubleshooting](SUPPORT.md).

## What stays local

- The Rust engine calls the [included gen-cypher 7.0.0 core](vendor/gen-cypher/README.md). XGEN protects files and catalogs. Vault seals individual keys internally with XChaCha20-Poly1305. Argon2id derives password material.
- The GTK window embeds a bundled Vue interface. Password and pattern dialogs, file selection and replacement confirmations are native. The web view receives file names, unlocked profile and group names, and public key information. The dedicated viewer handles decrypted content.
- Text, images, PDFs and supported GStreamer audio/video can be viewed temporarily. Other formats can still be encrypted and restored. Only explicit restoration tests anonymous file publication by creating and removing an empty directory entry before writing plaintext. File names and approximate sizes remain visible. Review [security boundaries](SECURITY.md) before relying on temporary viewing, local storage or replacement.

## Project

[Architecture and formats](docs/ARCHITECTURE.md) · [Security checks in French](docs/CONTROLES.fr.md) · [Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Maintainer checklist](docs/RELEASING.md)

Gen-Cypher Desktop is free software under the [GNU GPL version 3 or later](LICENSE), distributed without warranty. The bundled Rust core, fonts, icons and other components retain their [respective licenses](THIRD_PARTY.md).
