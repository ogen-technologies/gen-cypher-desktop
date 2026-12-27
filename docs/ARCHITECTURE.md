# Architecture and data formats

[Home](../README.md) · [Security boundaries](../SECURITY.md) · [Compatibility](../SUPPORT.md)

## Processes and authority

```mermaid
flowchart LR
    UI[Vue in WebKitGTK] -->|Actions and public IDs| Shell[GTK shell]
    Shell -->|Native choices and secret buffers| Engine[Rust engine]
    Engine -->|Session state and progress| Shell
    Shell -->|Filtered state| UI
    Engine --> Vault[gen-cypher Vault]
    Engine -->|Hardware ring factor| TPM[TPM 2.0]
    Engine -->|Linux ring or profile factor| Desktop[Secret Service]
    Shell -->|Confirmed account request| Manager[systemd user manager]
    Manager --> Policy[polkit]
    Engine -->|Checked descriptors| Files[Local storage]
    Engine -->|Verified data after isolation| Viewer[GTK viewer]
    Viewer -->|Media ranges| Engine
```

- **Window** — `native/header.c` builds a GTK title bar with the Gen-Cypher logo, page controls, lock and standard window operations. The title bar, desktop icon and web interface share `ui/gen-cypher.svg`. GTK owns the window handle and keyboard shortcuts. `ui/App.vue` provides a browser fallback for UI development. `Atelier.vue` combines temporary files and open profile references in a single selection. `ProfileNav.vue` and `LibraryDialog.vue` manage profiles and groups. `KeyPicker.vue` supplies common and per-file checkboxes. `KeyList.vue` and `KeyBadge.vue` use public metadata. The glyph is a visual aid. It has no authorization role.
- **Shell** — `src/shell.rs` and `native/shell.c` validate actions, open native GTK dialogs and forward selected paths. WebKit receives names, public identifiers, sizes, status and progress through a filtered projection. The embedded page runs in an ephemeral web view. Its CSP disallows remote resources and network requests.
- **IPC** — `src/ipc.rs` uses inherited Unix socket pairs and bounded, framed messages. Passwords and patterns use separate fixed-size locked buffers outside JSON. Profile import and pattern rotation require a second buffer. The engine executes operations serially. A reader thread accepts cancellation and a dedicated lock message. The shell ignores stale session updates while awaiting the lock acknowledgment.
- **Engine** — `src/engine.rs` owns session state and the selected items. `src/keys.rs` handles key lifecycle. `src/storage.rs` and `src/files.rs` validate Linux file identity, permissions and publication. `native/tpm.c` uses TPM2 ESAPI. There is no application network listener.
- **Viewer** — `src/viewer.rs` and `native/viewer.c` handle temporary rendering in a child process. The viewer initializes GTK and the necessary libraries, installs restrictions and confirms readiness before receiving plaintext. `native/isolation.c` synchronizes Landlock restrictions and seccomp filters across threads. Desktop and sound services still need local IPC.

### Commands and revocation

The discriminated unions in `ui/bridge/commands.ts` correspond to the Rust `Public` enum in `src/commands.rs`. Each intent contains a monotonic request number and the last revision shown in WebKit. GTK consumes an intermediate revision when preparing a batch. A cancellation must still refer to the displayed revision. A global lock takes priority even when that revision is stale. The engine rechecks its revision after native prompts. File choices additionally carry the current profile ID and keyring epoch. Unknown fields and private operations fail decoding at the public boundary. The separate `Internal` enum carries execution tokens and engine-only export selections. A normalized Rust view is used for shared validation and has no wire codec. The engine checks the number and form of native paths separately for each operation. `native/contract.h` supplies shared GTK constants to the Rust build.

`src/shell.rs` observes isolation evidence and extracts native confirmation plans. Before forwarding events, `src/projection.rs` filters each level of the response, including key lists, recovery metadata, file maps and errors. A new field stays private until its parent explicitly allows it. The state projection excludes absolute paths, recovery targets beyond their basename, backup receipts, file IDs from authenticated manifests, secret buffers and one-use tokens. Stable error codes carry categories and suggested actions. Authentication errors avoid distinguishing wrong passwords from damaged envelopes.

The native idle timer runs during nested GTK loops. A lock interrupts dialogs and invalidates the displayed state. In the engine, ordinary cancellation targets only requests already received. Lock or channel loss also revokes their pending replies. The shell checks that the lock response contains an empty workspace before accepting another session.

The viewer sends a heartbeat every ten seconds. The shell consumes this event without forwarding it to WebKit or resetting the idle timer. Key presses, button presses, scrolling and touch count as interaction. Progress and playback do not. The shell terminates an unresponsive engine after ten seconds awaiting lock acknowledgment or 120 seconds without a response during active work, including a preview.

## Direct network isolation

1. Before GTK, WebKit, application threads or the engine start, `src/isolation.rs` loads the desktop policy in `native/isolation.c` with thread synchronization. New children [inherit the filter across fork and exec](https://man7.org/linux/man-pages/man2/seccomp.2.html). The desktop allows Unix sockets and local `NETLINK_ROUTE` control for WebKit’s bubblewrap loopback setup. Engine and viewer filters allow only Unix sockets. All three restrict socket pairs to Unix and block `io_uring` setup, registration, submission and `pidfd_getfd`. A failed desktop installation or probe stops startup before WebKit or the engine loads.
2. Gen-Cypher Desktop checks the active seccomp mode and `no_new_privs`, then requires `EPERM` from IPv4 and IPv6 stream and datagram socket creation. Probes close any unexpectedly created descriptor immediately. They never bind, resolve addresses or transmit packets. A failed engine check at startup closes the channel. The viewer checks its descriptors before Landlock and verifies the filter before acknowledging readiness. Only then can plaintext enter its channel.
3. The shell checks inherited sockets before spawning children and periodically checks its current sockets and process tree via `/proc`. Both WebKit roles must appear under this filtered parent. Checking the seccomp flag alone cannot identify a filter. The startup order provides the inheritance evidence. Unknown ancestry, restricted procfs or unexpected descriptors prevent green. The tree is sampled every three seconds while the main loop polls. Engine snapshots also include local probe and descriptor results.
4. The shell merges these facts with viewer acknowledgments and failures, engine termination and the external TPM authorization lifecycle. A failed viewer handshake stays visible until a successful retry. The native header and the Vue security page consume one report. Only changes generate UI updates. A page request cannot set the native indicator. Connectivity changes on the host have no bearing on the report.

The optional TPM authorization uses a separate, fixed [systemd user service invocation](https://www.freedesktop.org/software/systemd/man/latest/systemd-run.html) after native confirmation. The filtered application keeps [no_new_privs](https://docs.kernel.org/userspace-api/no_new_privs.html) throughout its lifetime. The system service manager launches polkit independently and the indicator shows partial coverage during the request. The command accepts no application data or executable from the page. See [security boundaries](../SECURITY.md) for what local IPC and externally managed services can still do.

## File keys and recovery

The native action for generating a key carries a mandatory `keyBytes` value of 32 or 64. Rust validates it as `KeySize` and maps the value to `Usage::XgenK256` or `Usage::XgenK512`. The Vault creates the selected amount of random material and returns a handle. The catalog envelope always retains its independent K512 protection. See the [local Vault integration](../vendor/gen-cypher/README.md).

The public key ID is the hexadecimal encoding of the first 16 bytes returned by the Vault fingerprint function. Import checks the expected usage and recomputes the identifier when unsealing. The encrypted entry stores `bytes: 32` for a 32-byte key. Omitting `bytes` preserves the original 64-byte catalog encoding. Both sizes can reside in a single catalog. A key name can change, its material cannot.

| File | Magic | Protection and purpose |
| --- | --- | --- |
| `.kdb` | `KRYLOC01` | Persistent local keyring, passphrase plus TPM 2.0 |
| `.kds` | `KRYDES01` | Persistent Linux keyring, passphrase plus Secret Service factor |
| `.kpf` | `KRYPRF01` | Local profile, pattern plus Secret Service factor |
| `.kprofile` | `KRYPBK01` | Portable profile snapshot, independent passphrase, detached references |
| `.kkey` | `KRYKEY01` | Portable export of one file key, independent passphrase |
| `.kring` | `KRYRNG01` | Portable snapshot of the keyring, independent passphrase |
| `.gcypher` or legacy `.krypted` | `KRYPTD01` | Single-key file with an authenticated manifest and independently authenticated segments |
| `.gcypher` | `KRYPTD02` | Two to eight mandatory keys, randomized lookup tickets and a wrapped file key |

Integer fields use big endian. Catalogs start with the eight-byte magic, suite `0x0309`, a 16-byte salt, a 16-byte identifier, a two-byte TPM object length and the optional TPM object. Local objects are limited to 4,096 bytes. Portable exports have no TPM object.

Argon2id derives password material with fixed v1 parameters described in [SECURITY.md](../SECURITY.md). With a TPM keyring, part authorizes the TPM to unseal a random factor using a salted session. The Vault combines password-derived material and the local factor when present to derive distinct handles for sealing and catalog protection. A temporary session uses random, memory-only protection. The authenticated XGEN catalog binds the header as associated data. Each key entry carries a Vault-sealed blob bound to that header and key ID. Vault internally uses XChaCha20-Poly1305 for sealing.

The rename preserves the v1 magic values, associated data and key derivation labels byte for byte. The file header identifies an encrypted file. The suffix is a naming convention. Restoration strips either recognized suffix and uses a safe fallback name otherwise.

On a new installation, local keyrings and profiles live in `$XDG_DATA_HOME/gen-cypher-desktop` or the user's `.local/share/gen-cypher-desktop` directory, with owner-only permissions and a single-instance lock. Updates compare the previous encrypted contents before committing. Exports reseal the selected entries under a new envelope, write a private file, then reread and import it into a fresh session before marking the backup verified.

If the current directory is absent, the engine reuses the previous `krypted` directory and its existing lock. Both locations undergo the same ownership, permissions and symlink checks. There is no automatic copy or merge. New Secret Service entries use `com.ogen.GenCypherDesktop.LocalFactor`. Only a missing entry without a service error allows the engine to check the previous schema. Retiring a profile also handles its legacy factor.

## Local protection and profile lifecycle

`src/device.rs` checks the ability to open `/dev/tpmrm0` and distinguishes permission errors, missing or hidden devices, busy devices and other failures. Opening the device is a preliminary check. A successful TPM operation still needs a working ESAPI and owner hierarchy. `native/access.c` can request enrollment of the OS user in `tss` after checking the device group, obtaining native confirmation and requesting polkit authorization through the user service manager. Neither account nor group comes from the web view.

For a permission error, the native diagnostic checks the device type, owning group and group access bits. It distinguishes effective and supplementary process groups from account membership reported by `getgrouplist`. A membership change without an active process group produces `relogin`. A denial with the group already active produces `blocked`. Neither state offers another enrollment. The native handler rechecks eligibility after confirmation. A successful external request triggers a new engine snapshot, deferred while an operation is in progress. Only a successful read/write open of the character device yields `ready`.

The locked list derives its artwork and abbreviated code from public catalog IDs. The native prompt checks the full selected ID against the latest list for that provider and repeats the code. Icons and abbreviated codes are recognition aids only.

`src/envelope.rs` distinguishes local formats by magic and expected file type. `native/secret.c` stores a unique random 32-byte factor per Linux keyring or profile in the desktop's default persistent collection. Only an opaque ID and object type appear in the lookup attributes. Enrollment uses [libsecret storage](https://gnome.pages.gitlab.gnome.org/libsecret/func.password_store_sync.html) and verifies the returned value using [nonpageable lookup](https://gnome.pages.gitlab.gnome.org/libsecret/func.password_lookup_nonpageable_sync.html). A failed lookup at unlock never creates a replacement secret. Desktop operations are cancellable. The role of the local factor stays independent of the TPM format.

`native/pattern.c` collects the pattern outside WebKit. `src/profiles.rs` validates each catalog, binds actions to the active profile ID, and projects only names, sizes, group membership, IDs and status. Each local reference has a path and file identity. Loading or previewing reopens and checks the file. A stale selection leaves the existing work queue intact. A successful replacement updates the open profile's reference. Encrypted copies of classified files inherit their source group. File publication and catalog updates are separate operations, so an interrupted update may require relinking.

Group and reference edits commit a validated copy after checking the stored ciphertext. Changing a pattern requires the old pattern and a confirmed new one, then re-encrypts the catalog with a new salt. Profile deletion requires confirmation and reauthentication. It removes the index, then requests factor removal after syncing the directory. A failed cleanup may leave an unused factor. File contents and keyrings remain on disk.

A reference may include an encrypted `trace` containing the 32-byte random file identifier and the sorted key identifiers and lengths. It stores the most recent authenticated association. The UI only receives the key references. An older profile remains readable without this field. Adding the first association requires a current reader from then on, including for exported snapshots. This index has no event log or reverse index outside the profile.

Export detaches every reference, retaining its base name and any known association without an absolute path or filesystem identity. When a trace is present, relinking authenticates the same manifest identity and complete content with the required keys before committing. The engine rereads the written snapshot, authenticates it and compares the resulting catalog. Import rejects bound entries and path components. It creates a new profile with an independent identity, pattern and desktop factor. A GTK choice authorizes each new binding. Bulk relinking requires unambiguous exact base names, unchanged sizes and matching encryption status. Any mismatch cancels the entire batch. Without a trace, these checks cannot prove content identity. The engine does not scan directories. The global lock clears the profile, keyring, file queue and active viewer.

## File selection and recognition

`src/workshop.rs` validates the profile, keyring generation, file identifiers, mode and key choices. The focused key in the keyring manager has no effect on files. Explicit overrides replace the common choice. An empty set blocks encryption. Key deletion clears each affected choice. Changing keyrings discards all matches and assignments while leaving the open profile and file selection available.

`src/protection.rs` reads a bounded prefix. For previously classified files it first tries the recorded set and authenticates the manifest. Otherwise it checks the v1 manifest or the v2 tickets with keys in the one open keyring. It never searches combinations of keys. A ticket only identifies a candidate. The engine requires an authenticated manifest before reporting a verified set. Content authentication happens separately as segments are read.

A prepared batch binds an ordered list of file identities, keys and operation to a one-use random token. Only the GTK shell receives the token. It handles destination selection and mandatory replacement confirmation. The engine refuses replacement unless every required key is covered by a current backup check. The next engine action invalidates the plan. Execution reopens the sources and checks file identities. For decryption it authenticates the header again and compares the file and key identifiers to the verified match.

### Preflight and recovery

- `src/backups.rs` restores a portable export in a separate transient ring. Decoding unseals each entry with its declared key usage and checks the Vault fingerprint against the recorded ID. Only matching IDs and lengths acquire evidence. The application clears the keyring catalog’s owned names, identifiers and sealed entries on drop. Labels also appear in UI memory, where equivalent erasure cannot be guaranteed. Successful exports and imports also establish evidence. Each key references its latest checked backup path and Linux file stamp in the open ring. A stamp change, missing file or closed ring invalidates this evidence. Historical saved flags never grant replacement.
- `src/preflight.rs` checks the entire batch before writing a document. The engine accounts for remaining bytes per device, duplicate targets per directory identity, existing names, source stamps, destination permissions, secure staging and key availability. These estimates cannot reserve resources. The engine checks the destination device and inode again during processing. A missing or replaced directory stops the batch.
- `src/recovery.rs` persists the destination and planned manifest identity, key references and replacement choice before processing a classified source. Each subsequent profile edit preserves the space reserved for unfinished copy references. A new batch cannot reuse a pending destination. Final reference updates clear the corresponding intent. Snapshots strip pending records. On restart a user can reselect an unchanged original, verify and attach a surviving copy, or repair a missing source reference. If the output has already been classified separately, successful recovery reuses its reference and group. Recovery never repeats deletion. Temporary items and plaintext outputs have no persistent journal.
- `src/batch.rs` coordinates progress and per-file outcomes, including unprocessed files. Retry only selects eligible inputs for a new plan. A batch has no cross-file rollback.

## File operations

Both formats use suite `0x0309` and big-endian integers. Variable blocks have four-byte lengths. `KRYPTD01` goes directly from the suite to the encrypted XGEN manifest. The authenticated plaintext is a random 32-byte file ID followed by an eight-byte logical size.

`KRYPTD02` uses the following order after the suite.

1. A fresh 32-byte random value and a one-byte key count from 2 to 8. Together with the magic and suite these form the fixed prefix.
2. One XGEN ticket per key in ascending public ID order, limited to 4,096 bytes each. The encrypted recognition label is `gen-cypher-desktop/recognition/v2`. Associated data binds the label, fixed prefix and zero-based, one-byte slot number.
3. A wrapped random 64-byte file key, limited to 16,384 encoded bytes. The local Vault extension uses XGEN with the first handle as the primary key and all remaining handles as subkeys. It binds `gen-cypher-desktop/file-key/v2` and the entire preceding prefix. The application opens this envelope before encrypting data. The Vault API returns an XGEN session and keeps the raw file key internal.
4. The manifest encrypted under the file key, limited to 16,384 encoded bytes in both formats. Associated data covers all preceding bytes including the wrapped key. The v2 plaintext appends one 16-byte ID and one byte of key length per key to the v1 fields. Opening checks the full ordered list against the keys used.

Both formats then carry length-prefixed XGF3 segments of up to 64 KiB of plaintext. Each authenticates the format-specific domain, decoded manifest and eight-byte segment index. The reader bounds the record count, lengths and total size. The original file name remains visible. This container needs Gen-Cypher Desktop even when another program supports XGEN.

Encryption stages an encrypted file in the destination directory. The engine synchronizes it, decrypts and compares against the source, then publishes without overwriting an existing file. It checks the resulting identity before marking the content verified. Replacement also requires native confirmation, owner checks, a private writable directory and a single hard link. The engine checks backup evidence again before removal. A failure after publication can leave both versions.

Explicit restoration tests [anonymous file creation](https://man7.org/linux/man-pages/man2/open.2.html) and [publication by link](https://man7.org/linux/man-pages/man2/link.2.html) with an empty file under a random name. This probe is removed before document processing. The engine writes verified data into an anonymous file, [synchronizes the file](https://man7.org/linux/man-pages/man2/fsync.2.html), checks for cancellation and changed file or directory identities, then links the output without overwriting another file and synchronizes the directory. Restoration preserves the encrypted input. It restores the content without the original permissions, timestamps, owners or extended attributes.

## Limits

| Resource | Current behavior |
| --- | --- |
| Selection | Up to 256 temporary files and up to 256 files per operation, UTF-8 paths, no symbolic links |
| File size | Up to 1 TiB logical data per file. This is a format bound, independent of available memory, disk and time. |
| Keyring | Up to 1,024 entries |
| Local keyrings | Up to 512 TPM keyrings and 512 Linux keyrings. Capacity is checked before enrollment. |
| Library | 128 local profiles, up to 64 groups and 512 references per profile, 1 MiB decoded catalog |
| Text | UTF-8 without NUL, up to 8 MiB |
| Images | PNG, JPEG, GIF, WebP, first frame only, up to 64 MiB, 40 megapixels and 16,384 pixels per side |
| PDF | Up to 64 MiB, subject to Poppler support. Password-protected PDFs are unsupported. |
| Audio and video | Signature recognition and installed GStreamer codecs. Authenticated ranges are read on demand. A corrupt later segment can be reported after playback starts. |

See the [build and test matrix](BUILD.md) and [French user guide](../README.fr.md).
