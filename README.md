<p align="center"><img src="ui/gen-cypher.svg" alt="" width="72" height="72"></p>
<h1 align="center">Gen-Cypher Desktop</h1>
<p align="center">Encrypt, organize and preview files locally on Linux</p>
<p align="center"><a href="README.fr.md"><b>Français</b></a> · <a href="#install-on-ubuntu">Install</a> · <a href="docs/GUIDE.md">User guide</a> · <a href="SUPPORT.md">Help</a> · <a href="SECURITY.md">Security</a> · <a href="CHANGELOG.md">What's new</a></p>

Gen-Cypher Desktop works offline. Protect files with keys from several open keyrings, keep their locations in an encrypted profile and [preview documents and media](docs/GUIDE.md#viewing-limits) without saving a decrypted copy. The Rust engine uses XGEN v7 from gen-cypher.

**v2.2.1** · Ubuntu 26.04 x86-64 · French interface · Optional TPM 2.0 · [GPL-3.0-or-later](LICENSE)

![The Atelier with a profile, two open keyrings and two keys selected for an encrypted copy of Notes de réunion.txt](docs/images/multi-rings.png)

*In this example, the original stays in place. Opening the encrypted copy requires both Documents and Identité. All screenshots use fictional data.*

## Install on Ubuntu

Look for `gen-cypher-desktop_2.2.1_amd64.deb` and `SHA256SUMS` in the same [GitHub release](https://github.com/ogen-technologies/gen-cypher-desktop/releases). If the package is unavailable, [build from source](#build-from-source). Before an upgrade, [test your backups](docs/GUIDE.md#verify-backups-before-replacement) and close the app.

Download both files to an empty folder and verify their origin independently. The checksum detects a changed download. It cannot authenticate the publisher. Run the following in that folder.

```sh
grep -E '^[0-9a-f]{64}  gen-cypher-desktop_2\.2\.1_amd64\.deb$' SHA256SUMS | sha256sum --check - &&
  sudo apt install ./gen-cypher-desktop_2.2.1_amd64.deb
```

Open **Gen-Cypher Desktop** from the app grid or run `gen-cypher-desktop` as your regular user. Check the installed version with `gen-cypher-desktop --version`. [See the first launch](docs/images/desktop.png).

## Try it with a disposable file

1. Under **Trousseaux → Session temporaire**, select **Ouvrir une session** and **Créer une clé**. Temporary keys disappear on lock, after five minutes of inactivity or on exit.
2. Select **Exporter le trousseau**. Keep the encrypted backup and its passphrase separately. Use **Tester ma sauvegarde** to verify the export.
3. In **Atelier → Chiffrer**, add a sample document, select the key and choose **Créer une copie chiffrée**. Keep the original.
4. Once all temporary keys are backed up, lock with **Ctrl + L**. Under **Trousseaux**, choose **Importer une sauvegarde**. In **Atelier → Déchiffrer**, add the `.gcypher` file, choose **Restaurer une copie** in a different private folder and compare it with the original.

**Keep your originals until you have [tested recovery](docs/GUIDE.md#try-a-round-trip).** A file can require one to eight distinct keys. Losing any required key can make the file permanently unreadable. No independent security assessment of the application and its XGEN integration accompanies this release.

## What to keep

| File | What it contains | How to use it |
| --- | --- | --- |
| `.gcypher` | Encrypted file contents | Keep a separate copy. The Atelier [recognizes the required keys](docs/GUIDE.md#choose-keys-in-the-atelier) across open keyrings. |
| `.kkey` or `.kring` | An encrypted backup of one key or one keyring | [Export each keyring](docs/GUIDE.md#work-with-several-keyrings) after adding keys. Keep the passphrases separately. |
| `.kprofile` | File references, groups and saved key associations | [Organize files](docs/GUIDE.md#keep-an-encrypted-library) before exporting. You need the export pattern, the actual files and their keys to recover your library. |

**Pattern resume.** Open your profile and choose **Ouvrir avec reprise** for each local keyring. If several keyrings are already open, **Gérer la reprise** shows the number authorized and lets you choose which ones to authorize next. Look for **Suspension après 5 min** in the Atelier footer. After five minutes without input you can [resume with the local pattern](docs/GUIDE.md#resume-with-a-local-pattern). A temporary or strict-mode keyring triggers a full lock. **Ctrl + L** always revokes resume access.

**Hidden preview.** In the [viewer](docs/GUIDE.md#copy-text-from-a-preview), choose **Copier tout** to copy plain text or permitted PDF text without displaying it. Use **Dévoiler**, **Masquer** or **Ctrl + R** to change visibility. Switching windows hides the document again.

**Adding a file is temporary.** Open a profile and use **Organiser** or drag the selection onto a group to find it after restarting.

**Copying text shares it with other apps.** The [copy button on a file row](docs/GUIDE.md#copy-text-directly-from-a-file) works for supported text files and PDFs. Gen-Cypher withdraws its clipboard entry after 30 seconds. Clipboard history can retain a copy.

## Build from source

Install the [Linux prerequisites](docs/BUILD.md), then run these commands from the project directory.

```sh
npm ci --ignore-scripts
npm run desktop
```

Relaunch with `./scripts/gen-cypher-desktop`. The [build guide](docs/BUILD.md) also covers testing and packaging.

[User guide](docs/GUIDE.md) · [Troubleshooting and recovery](SUPPORT.md) · [Network isolation](docs/GUIDE.md#check-network-isolation) · [Report a security issue](SECURITY.md) · [Architecture](docs/ARCHITECTURE.md) · [Contributing](CONTRIBUTING.md) · [Third-party licenses](THIRD_PARTY.md)
