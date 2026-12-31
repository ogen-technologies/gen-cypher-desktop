# Gen-Cypher Desktop user guide

[Home and installation](../README.md) · [Guide en français](GUIDE.fr.md) · [Recovery](../SUPPORT.md) · [Security](../SECURITY.md)

The interface is in French. This guide uses the labels you will see on screen. Screenshots use fictional data. Keep your original files until you have tested both key recovery and file restoration.

| Goal | Where to start |
| --- | --- |
| Encrypt and restore a first file | [Try a round trip](#try-a-round-trip) · [Verify key backups](#verify-backups-before-replacement) |
| Combine keys from different keyrings | [Open keyrings](#work-with-several-keyrings) · [Choose keys for each file](#choose-keys-in-the-atelier) |
| Find files after restarting | [Save references and export a profile](#keep-an-encrypted-library) |
| Read or copy text | [Copy from a row](#copy-text-directly-from-a-file) · [Select text in a preview](#copy-text-from-a-preview) · [Supported formats](#viewing-limits) |
| Understand protections | [Network indicator](#check-network-isolation) · [What stays local](#what-stays-local) |
| Recover after an interruption | [Recovery steps](../SUPPORT.md#recover-an-interrupted-encryption) |

## Choose a keyring

For persistent keyrings, choose **TPM 2.0** or **Linux**. Linux keyrings and library profiles require a persistent Secret Service collection in your graphical session. Temporary sessions and portable exports work independently of both. Viewing requires a kernel with Landlock ABI 8 and the local media libraries. See **Sécurité** for diagnostics.

Click anywhere on a keyring row or focus **Ouvrir** and press **Enter**. In the open keyring, the highlighted action reflects the current need for key creation, export or verification. You can return to the Atelier with your file selection intact.

Each locked keyring has a colored keyring symbol, a protection type, a short public code and a status. Check the code in the native password prompt. The name stays private until unlock. Symbols can repeat. After TPM enrollment, **Reconnexion nécessaire** means you should export temporary keys, sign out of Linux and sign back in. See [TPM troubleshooting in French](../SUPPORT.md#accès-au-tpm-sous-linux) if access remains blocked.

![Locked Linux and TPM keyrings with synthetic public identifiers](images/rings.png)

## Check network isolation

Hover over the title-bar indicator or activate it for details. The **Sécurité** page shows the same checks. **Traitement local** is neutral while checking or previewing the web UI. **Réseau isolé** means the application tree has verified restrictions on direct IP socket creation. **Isolation partielle** indicates incomplete coverage or a possible remaining access path. **Isolation indisponible** signals a failed protection or an unavailable engine.

Gen-Cypher Desktop checks its own processes without contacting any host. Local IPC, desktop services, mounted storage and applications outside this process tree have separate trust boundaries. See [security limits](../SECURITY.md) and [implementation details](ARCHITECTURE.md).

## Try a round trip

[See the Atelier at first launch](images/desktop.png)

1. Open **Trousseaux**. Create a local keyring or choose **Ouvrir une session** under **Session temporaire**. Choose **Créer une clé**, give it a name and [select 32 or 64 bytes](images/create-key.png).
2. **Exporter** saves one key as a password-protected `.kkey`. **Exporter le trousseau** saves a `.kring` snapshot. Use a long, unique passphrase. Store a separate copy of the export and keep its passphrase apart.
3. Use **Tester ma sauvegarde** with the export password. Confirm that the keys you intend to use show **Sauvegarde vérifiée** in the open keyring.
4. In **Atelier → Chiffrer**, select a disposable file and check its keys under **Clés du lot**. Choose **Créer une copie chiffrée** to keep the original. Choose the destination again if the list of files to process or their assigned keys changes.
5. Once all temporary keys are backed up, lock with **Ctrl+L**. In **Trousseaux**, use **Importer une sauvegarde** to open the export in a temporary session.
6. In **Atelier → Déchiffrer**, select the `.gcypher` file. **Consulter en mémoire** opens one file in a temporary viewer. To check recovery, choose **Restaurer une copie**, pick a private folder and compare the resulting plaintext file with the original.

Export again whenever you add keys. Locking, quitting or five minutes of inactivity can discard the only copy of an unsaved temporary key. There is no password reset or recovery key held by a service.

## Remove a local keyring

In **Trousseaux**, choose **Supprimer…** beside the public code, or the trash icon on narrow screens. For an open keyring, use **Supprimer le trousseau…** below the keys. All its keys need verified backups. A temporary session can simply be closed.

**Removal is also possible while locked, including without a working TPM or password.** In that case the engine cannot check the keys or their backups. Verify the provider and retype the public code in the native window, then explicitly confirm. This protects against selection mistakes. It does not authenticate the user. Files, profiles and portable backups stay in place. Losing a required key can permanently prevent access.

## Update a keyring backup

After adding a key, choose **Trousseaux → Exporter le trousseau**, select the existing `.kring` and confirm replacement if prompted. Enter the **current backup password** and select **Mettre à jour**. This password can differ from the keyring password. The app checks that the open keyring contains every previously exported key and verifies the new backup before replacing the file.

If a key is missing, import the old backup first or keep both versions under different names. To change the password or use a filesystem that cannot safely replace the file, export under a new name. Test the new backup and keep a separate copy. See [backup troubleshooting](../SUPPORT.md#update-a-keyring-backup).

## Verify backups before replacement

With the relevant keyring open, use **Trousseaux → Tester ma sauvegarde** to open a `.kkey` or `.kring` with its export password in an isolated in-memory keyring. The result gives the recovered count and the number matching the selected keyring. When several keyrings are open, a test started from the Atelier compares against all of them and counts each matching key ID once. No keys are added. To enable **Remplacer les originaux**, keep verified backups covering every required key connected.

A local keyring remembers up to two verified paths per key in a separate encrypted `.checks` file. The engine rechecks the backup bytes at unlock without saving your export password. A rename or color change leaves coverage intact. Only new keys need an additional backup. For an older export marked **Déjà sauvegardée**, test the existing file once with the relevant keyring open. If a drive was disconnected, reconnect it and choose **Revérifier les copies**. Test a moved or changed backup at its new location. Temporary sessions keep checks in memory only. Keep testing full recovery independently.

![A recovery test confirms both Documents and Voyages. Archives still needs a backup.](images/keys.png)

Each attempt to replace originals or restore plaintext requires a new decision, including after a cancelled dialog. The native replacement confirmation lists the files and their keys. The engine checks the batch before processing and verifies each encrypted copy before removing its source name. File names remain visible and deletion cannot guarantee physical erasure. Each file commits independently.

Replacement requires a single hard link and ownership of the file and its parent directory. Common Ubuntu modes such as `0775` for directories and `0664` for files are accepted when the engine can confirm a local user-private group on a supported filesystem. Shared or indeterminate write access can still prevent replacement. See [troubleshooting](../SUPPORT.md).

**After an interruption**, reopen the profile and review [Traitement interrompu](images/recovery.png) for previously classified files. Recovery verifies copies in full, preserves existing versions and keeps the group of an already classified copy. For temporary selections and plaintext restoration, inspect the destination directly. See [recovery instructions](../SUPPORT.md#recover-an-interrupted-encryption).

## Work with several keyrings

Choose **Trousseaux → Ouvrir un autre trousseau** or the **+** beside the keyring in the Atelier. Each keyring opens with its own credentials. Select a card under **Ouverts dans l’Atelier** to manage that keyring. Creating, importing, renaming, deleting and exporting apply to that card. Each `.kring` backup covers a single keyring. Back up every contributing keyring separately.

The Atelier lists each key once. A **+1** beside its source means another open keyring holds the same key. Select **Agrandir la liste des clés** to see all sources, search by key or keyring name and apply your selection. You can have several Linux and TPM keyrings and one temporary session open, with up to 4,096 entries in total including duplicates. Each keyring holds up to 1,024 entries.

![Travail is selected for management while Personnel remains unlocked](images/open-rings.png)

Here **Travail** has three entries and **Personnel** has two. The Atelier shows four distinct keys because **Documents** and **Documents partagés** share an identifier. Search for Personnel in the expanded picker to see both locations.

![Results for Personnel with both locations of Documents and the separate Identité key](images/key-sources.png)

**Verrouiller ce trousseau** closes only the managed keyring. Files stay selected. If a required key becomes unavailable, the engine clears the entire affected encryption choice. Review the selection before encrypting. A profile stores authenticated key identifiers. Open keyrings supply the current labels and colors. Use **Ctrl+L** to lock everything.

## Choose keys in the Atelier

![Two selected keys protect a copy of Notes de réunion.txt while the original stays in place](images/library.png)

- Select one to eight keys across all unlocked keyrings. **Every key selected for a file is required to open it.** Losing any one of them can make the file permanently inaccessible. Keep tested backups of all of them.
- Expand a key in **Trousseaux** to read its full identifier or find associated files. Shapes and colors can repeat. Expanding the details leaves file assignments unchanged.
- Click a file’s colored dots to override the batch selection. **Appliquer** saves the override for this session. **Hériter du lot** returns to the common selection. An empty selection prevents encryption.
- Select encrypted files in **Déchiffrer**. The engine searches all open keyrings for each file’s required keys. A partial match can indicate a missing key or a damaged file. Open another keyring to check the selected files again.
- After a replacement, the Atelier stays in **Chiffrer** and deselects the completed originals. Expand the report and choose **Voir dans Déchiffrer** to select their encrypted versions. This action opens no document and writes no plaintext.
- Use the key filter to find associated files. A profile stores the last authenticated association. A saved association speeds up matching. The engine authenticates the manifest again before use and verifies content as it reads it.

Click the key dots beside **Contrat.pdf.gcypher** to see its two required keys. **Clés mémorisées** means that the profile remembers the association. **Documents partagés** is another copy of **Documents**. Choose **Vérifier** to check the manifest against the available keys.

![The contract requires Documents and Identité. The details list their identifiers, sizes and available keyrings.](images/file-keys.png)

![The Atelier recognizes both keys for the selected PDF and offers in-memory viewing](images/decrypt.png)

**Clés authentifiées** means the manifest passed authentication. **Contenu vérifié** means the entire content was checked. During playback only the segments read so far have been checked.

## Copy text directly from a file

Use the overlapping sheets icon **Copier le texte** on a text or PDF row. This works independently of the batch selection. Verify the file name in the native dialog and confirm. Encrypted files require all their keys and full content verification. No preview window opens and no plaintext document is written.

![The native prompt identifies original.txt and offers Cancel or Copy text](images/copy-confirm.png)

The action uses the file name to offer a shortcut for common text extensions and extensionless files, including names ending in `.gcypher` or `.krypted`. The engine checks the actual contents. Text must be complete UTF-8 without NUL bytes. PDFs can be up to 64 MiB. Copying is limited to 8 MiB of text. Use **Effacer la copie** to withdraw the offer early, or lock the application. The button disappears when the app detects a change of ownership. After 30 seconds it withdraws its own offer if still active. A newer copy stays available. Other apps or a clipboard history can keep a copy.

## Copy text from a preview

Every **Consulter en mémoire** preview opens with the document hidden. Use **Copier tout** to copy text from a supported document without displaying it.

![A hidden native preview with reveal and copy-all controls](images/viewer-masked.png)

Click **Dévoiler** to show the document or start playback. **Masquer** or switching windows hides the document and pauses playback. Returning to the window keeps the cover in place. The cover protects against onlookers. Data needed for preview or copying can still be in memory. **Ctrl + R** toggles visibility. Once revealed, select text with the pointer and click **Copier** or press **Ctrl + C**. **Ctrl + A** selects the document. **Copier tout** or **Ctrl + Shift + C** copies all text, including other pages of a PDF. Use **Ctrl + F** to search a text file. Copies contain up to 8 MiB of plain text. PDFs must allow copying and contain extractable text. There is no OCR.

![A selection in the native viewer with separate copy and copy-all controls](images/viewer.png)

**The system clipboard is shared.** Paste while the viewer is open. **Effacer** withdraws its clipboard offer. The viewer also requests removal after 30 seconds or on normal close if it still owns the copy. Clipboard managers, synchronization services and other applications can retain plaintext. Avoid copying secrets you need to keep inside the viewer.

## Viewing limits

| Content | In-memory viewer |
| --- | --- |
| Text | Up to 8 MiB of UTF-8 without NUL bytes |
| Images | PNG, JPEG, GIF and WebP, first frame only. Up to 64 MiB, 40 megapixels and 16,384 pixels per side |
| PDF | Up to 64 MiB. Poppler must be able to open the document without a password |
| Audio and video | Supported signatures and installed GStreamer codecs. Playback verifies the portions it reads |

You can encrypt and restore files even if the viewer cannot display them. The limits are 256 files per batch and 1 TiB of logical content per file. Restoration writes a new private file. The original owner, permissions, timestamps and extended attributes are not preserved. File names and approximate sizes remain visible.

## Keep an encrypted library

Choose **Profils** in the title bar or press **Ctrl+4**. Locked profiles show a symbol and a public code. With a profile open, the same control opens its settings. Choose **Exporter le profil** for a portable snapshot of previously saved references.

![The profile picker shows two locked profiles with distinct symbols and public codes](images/profiles.png)

- Use **Atelier → Organiser** to save selected references into a group. Create a profile and confirm a pattern of 8 to 16 distinct points on the native 4 × 4 grid. The profile also needs a random secret stored by the desktop. Choose a long, unpredictable pattern and remember the short profile code. Locking hides profile names.
- The native dialog keeps the pattern visible between clicks. **Ctrl+H** hides or reveals it. After ten seconds without input or when the window loses focus, the trace hides and the point count stays visible. Avoid screen sharing while entering a pattern.
- Search, regroup or process saved files directly. The profile follows replacements and adds encrypted copies to the same group. Grouping a plaintext file leaves it in plaintext.
- Create a group with **+** next to **Classement**. Custom groups appear directly below **Tous les fichiers**, before **Temporaires** and **Sans groupe**. Drag a checked file by its name to a group on the left or to **Sans groupe**. The drop saves temporary references and regroups existing ones in one step. Only checked rows visible through the current filters are included. Dragging an unchecked row acts on that file alone. **Esc** cancels. Keyboard users can choose **Organiser** or **Déplacer**. Reopening the same profile restores the saved list. **Ajouter** alone leaves files temporary.
- **Exporter le profil** previews what will be included in the `.kprofile` snapshot. Choose **Organiser d’abord** to save temporary references, then export again. Only groups, profile name, saved names, sizes, encryption status and known key associations travel with the profile. Back up files and keys separately.
- A dedicated pattern of 8 to 16 distinct points is the only secret protecting the portable copy. Anyone with a copy can guess offline. Choose a long, unpredictable pattern distinct from the local one. **Restaurer** prompts for the export pattern (the original password for older snapshots), then creates a fresh profile with a new local pattern. Reconnect trusted files explicitly with **Relier les fichiers** or **Relier**. See [recovery instructions](../SUPPORT.md#recover-a-library).
- **Ctrl+L** closes the profile, all open keyrings and the viewer and clears the working selection. Export temporary keys first. The five-minute inactivity timer continues during playback and file processing. Lock stops pending writes at the next check. A filesystem operation already in progress may finish. After an interruption, check both versions and test the backup before relying on it.

![Dropping checked files into a group in the open profile](images/group-drag.png)

![Reviewing saved references and excluded temporary files before export](images/profile-export.png)

![Organizing a sample PDF into a new group while leaving the file on disk](images/organize.png)

### Resume with a local pattern

By default, five minutes without interaction close every keyring and the profile. To opt in for the current session, open the local profile with **Ctrl+4**. In **Trousseaux**, choose **Ouvrir avec reprise** for each local keyring. Check the profile name and code in the native password prompt. For one open keyring, choose **Activer la reprise** in the Atelier. With several open, **Gérer la reprise · 1/2** means you have authorized one of two. Click it, check the name and code of the keyring in strict mode, then choose **Autoriser** on its row. You can also use **Autoriser la reprise** in **Trousseaux**.

![Choosing pattern resume or strict mode for an individual local keyring](images/session-opening.png)

Check for **Activée pour cette session**. A temporary or unapproved keyring keeps the entire workspace in strict mode. Back up temporary keys before closing that keyring. In the Atelier footer, click **Verrouillage après 5 min** or **Suspension après 5 min** to review permissions. When resume is available, click **Suspendre** to try a manual pause. An open preview closes before suspension. A native dialog or a file operation still running at the idle limit causes a full lock. The lock message explains the reason until dismissed or the next interaction.

![Suspended session with remaining time, pattern resume and full lock](images/suspended.png)

While suspended, names are hidden and file and key operations are blocked. Choose **Reprendre avec le schéma** and enter the original local pattern. The keyrings, temporary file references and key assignments return. Select files and a destination again. Previous confirmations and the application's clipboard offer are discarded.

The full lock deadline is 30 minutes after the last input before suspension, leaving roughly 25 minutes after automatic suspension. The first approval also sets a four-hour limit. Three wrong patterns, **Ctrl+L**, exit, detected screen lock, sleep or seat switch revoke the session. A catalog change can also force a full lock. Unlock the profile and each keyring again to start over. A portable profile backup cannot restore a session.

After resume, start the export, backup update or removal directly. The native prompt asks for the relevant keyring password and continues the action upon confirmation. You can cancel before the final confirmation. The backup file still has its own password. Confirm all resumed keyrings still open before exporting or removing the profile or changing its pattern. **Désactiver la reprise** returns to strict mode and preserves pending password checks. Anyone who knows your pattern and can access your logged-in desktop may read documents during the resume window. Use **Ctrl+L** before leaving the computer.

### Remove a locked profile

If a profile is open, back up temporary keys, finish recovery work and export any catalog you want to keep before locking with **Ctrl+L**. In **Profils → Supprimer des profils…**, select individual public codes or all visible profiles. A filter change clears the selection. Check the codes in the native dialog and confirm with **Supprimer**. Cancel is the default.

![Choosing locked profile codes for removal](images/profile-removal.png)

This works even with an unreadable catalog or forgotten pattern. Removal discards local organization, recorded key associations and recovery records, and requests cleanup of the corresponding desktop secret. Files, keyrings and portable backups remain intact. Restoration requires a previous `.kprofile` export. Check the remaining profiles after any interruption.

## Keys and compatibility

| File key | Creating and recovering it |
| --- | --- |
| 32 bytes / 256 bits | Supported for new keys, mixed keyrings and portable backups |
| 64 bytes / 512 bits | Default. Preserves compatibility with older single-key files and 64-byte backups |

Both sizes use XGEN v7 and can coexist in one keyring. Key length alone does not quantify security. Compare the full public identifier. Colors can repeat. Renaming a key preserves its identity.

**Compatibility** — Single-key files retain the v1 format. Multi-key files use v2 and reveal the number of keys. Builds predating multi-key support cannot read v2 files, local profiles awaiting recovery, or profiles and snapshots containing the new encrypted key associations. Keep a backup before updating a profile. Portable key export formats are unchanged.

**Upgrading a 64-byte-only keyring** — If you also use a build that supports only 64-byte keys, verify a separate export of those keys before adding a 32-byte key. That build cannot open a mixed keyring. See [migration and troubleshooting](../SUPPORT.md).

### Customize icons

Open a keyring in **Trousseaux**. Click the palette on the keyring or a key, preview a color, then choose **Appliquer**. Arrow keys move between options and Escape cancels. **Automatique** restores the original color derived from the public identifier. Changing a badge preserves its shape, selection, key material and verified backup status.

![Preview of a mint badge for Documents with the automatic violet color available below](images/colors.png)

The workshop uses these colors for key selection, filters and file dots. The keyring’s color remains visible while locked. Per-key choices are encrypted locally, scoped to the open keyring and excluded from portable exports. Renaming a key preserves the choice. Temporary sessions forget colors on close.

## What stays local

- The Rust engine calls the [included gen-cypher 7.0.0 core](../vendor/gen-cypher/README.md). XGEN protects files and catalogs. Vault seals individual keys internally with XChaCha20-Poly1305. Argon2id derives password material.
- The GTK window embeds a bundled Vue interface. Password and pattern dialogs, file selection and replacement confirmations are native. The web view receives file names, unlocked profile and group names, and public key information. The dedicated viewer handles decrypted content.
- Text, images, PDFs and supported GStreamer audio/video can be viewed temporarily. Other formats can still be encrypted and restored. Only explicit restoration tests anonymous file publication by creating and removing an empty directory entry before writing plaintext. File names and approximate sizes remain visible. Review [security boundaries](../SECURITY.md) before relying on temporary viewing, local storage or replacement.
