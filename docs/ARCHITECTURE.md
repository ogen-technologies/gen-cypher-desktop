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

- **Window** — `native/header.c` builds a GTK title bar with the original shield, page controls, lock and standard window operations. GTK owns the window handle and keyboard shortcuts. `ui/App.vue` provides a browser fallback for UI development. `LibraryView.vue` and `LibraryDialog.vue` render the currently open catalog. `KeyList.vue` and `KeyBadge.vue` use public metadata. The glyph is a visual aid. It has no authorization role.
- **Shell** — `src/shell.rs` and `native/shell.c` validate actions, open native GTK dialogs and forward selected paths. WebKit receives names, public identifiers, sizes, status and progress through a filtered projection. The embedded page runs in an ephemeral web view. Its CSP disallows remote resources and network requests.
- **IPC** — `src/ipc.rs` uses inherited Unix socket pairs and bounded, framed messages. Passwords and patterns use separate fixed-size locked buffers outside JSON. Profile import and pattern rotation require a second buffer. The engine executes operations serially. A reader thread accepts cancellation and a dedicated lock message. The shell ignores stale session updates while awaiting the lock acknowledgment.
- **Engine** — `src/engine.rs` owns session state and the selected items. `src/keys.rs` handles key lifecycle. `src/storage.rs` and `src/files.rs` validate Linux file identity, permissions and publication. `native/tpm.c` uses TPM2 ESAPI. There is no application network listener.
- **Viewer** — `src/viewer.rs` and `native/viewer.c` handle temporary rendering in a child process. The viewer initializes GTK and the necessary libraries, installs restrictions and confirms readiness before receiving plaintext. `native/isolation.c` synchronizes Landlock restrictions and seccomp filters across threads. Desktop and sound services still need local IPC.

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
| `.gcypher` or legacy `.krypted` | `KRYPTD01` | Encrypted file with an authenticated manifest and independently authenticated segments |

Integer fields use big endian. Catalogs start with the eight-byte magic, suite `0x0309`, a 16-byte salt, a 16-byte identifier, a two-byte TPM object length and the optional TPM object. Local objects are limited to 4,096 bytes. Portable exports have no TPM object.

Argon2id derives password material with fixed v1 parameters described in [SECURITY.md](../SECURITY.md). With a TPM keyring, part authorizes the TPM to unseal a random factor using a salted session. The Vault combines password-derived material and the local factor when present to derive distinct handles for sealing and catalog protection. A temporary session uses random, memory-only protection. The authenticated XGEN catalog binds the header as associated data. Each key entry carries a Vault-sealed blob bound to that header and key ID. Vault internally uses XChaCha20-Poly1305 for sealing.

The rename preserves the v1 magic values, associated data and key derivation labels byte for byte. The file header identifies an encrypted file. The suffix is a naming convention. Restoration strips either recognized suffix and uses a safe fallback name otherwise.

On a new installation, local keyrings and profiles live in `$XDG_DATA_HOME/gen-cypher-desktop` or the user's `.local/share/gen-cypher-desktop` directory, with owner-only permissions and a single-instance lock. Updates compare the previous encrypted contents before committing. Exports reseal the selected entries under a new envelope, write a private file, then reread and import it into a fresh session before marking the backup verified.

If the current directory is absent, the engine reuses the previous `krypted` directory and its existing lock. Both locations undergo the same ownership, permissions and symlink checks. There is no automatic copy or merge. New Secret Service entries use `com.ogen.GenCypherDesktop.LocalFactor`. Only a missing entry without a service error allows the engine to check the previous schema. Retiring a profile also handles its legacy factor.

## Local protection and profile lifecycle

`src/device.rs` checks the ability to open `/dev/tpmrm0` and distinguishes permission errors, missing or hidden devices, busy devices and other failures. Opening the device is a preliminary check. A successful TPM operation still needs a working ESAPI and owner hierarchy. `native/access.c` can request enrollment of the OS user in `tss` after checking the device group, obtaining native confirmation and requesting polkit authorization through the user service manager. Neither account nor group comes from the web view.

`src/envelope.rs` distinguishes local formats by magic and expected file type. `native/secret.c` stores a unique random 32-byte factor per Linux keyring or profile in the desktop's default persistent collection. Only an opaque ID and object type appear in the lookup attributes. Enrollment uses [libsecret storage](https://gnome.pages.gitlab.gnome.org/libsecret/func.password_store_sync.html) and verifies the returned value using [nonpageable lookup](https://gnome.pages.gitlab.gnome.org/libsecret/func.password_lookup_nonpageable_sync.html). A failed lookup at unlock never creates a replacement secret. Desktop operations are cancellable. The role of the local factor stays independent of the TPM format.

`native/pattern.c` collects the pattern outside WebKit. `src/profiles.rs` validates each catalog, binds actions to the active profile ID, and projects only names, sizes, group membership, IDs and status. Each local reference has a path and file identity. Loading or previewing reopens and checks the file. A stale selection leaves the existing work queue intact. A successful replacement updates the open profile's reference. File publication and catalog updates are separate operations, so an interrupted update may require relinking.

Group and reference edits commit a validated copy after checking the stored ciphertext. Changing a pattern requires the old pattern and a confirmed new one, then re-encrypts the catalog with a new salt. Profile deletion requires confirmation and reauthentication. It removes the index, then requests factor removal after syncing the directory. A failed cleanup may leave an unused factor. File contents and keyrings remain on disk.

Export detaches every reference, retaining a base name without a path or identity. The engine rereads the written snapshot, authenticates it and compares the resulting catalog. Import rejects bound entries and path components. It creates a new profile with an independent identity, pattern and desktop factor. A GTK choice authorizes each new binding. Bulk relinking requires unambiguous exact base names, unchanged sizes and matching encryption status. Any mismatch cancels the entire batch. These checks do not prove content identity. The engine does not scan directories. The global lock clears the profile, keyring, file queue and active viewer.

## File operations

The file magic and two-byte suite are followed by a four-byte manifest length and an authenticated XGEN manifest. The decoded manifest contains a random 32-byte file ID and an eight-byte logical size. Each subsequent record starts with a four-byte length. An XGF3 record holds up to 64 KiB of plaintext and authenticates the manifest contents and segment index under a domain-specific prefix. The reader bounds the record count, lengths and total size. The file name is external and remains visible. This container needs Gen-Cypher Desktop even when another program supports XGEN.

Encryption stages an encrypted file in the destination directory. The engine synchronizes it, decrypts and compares against the source, then publishes without clobbering another destination. Replacement additionally requires native confirmation, owner checks, a private writable directory, a single hard link and a final identity check before unlinking the original. Failures after publication can leave both versions. Restoration uses `O_TMPFILE` and links the result only after verification. Plaintext restoration always leaves the encrypted input in place. Restored content does not include original permissions, timestamps, owners or extended attributes.

## Limits

| Resource | Current behavior |
| --- | --- |
| Selection | Up to 256 regular files, UTF-8 paths, no symbolic links |
| File size | Up to 1 TiB logical data per file. This is a format bound, independent of available memory, disk and time. |
| Keyring | Up to 1,024 entries |
| Local keyrings | Up to 512 TPM keyrings and 512 Linux keyrings. Capacity is checked before enrollment. |
| Library | 128 local profiles, up to 64 groups and 512 references per profile, 1 MiB decoded catalog |
| Text | UTF-8 without NUL, up to 8 MiB |
| Images | PNG, JPEG, GIF, WebP, first frame only, up to 64 MiB, 40 megapixels and 16,384 pixels per side |
| PDF | Up to 64 MiB, subject to Poppler support. Password-protected PDFs are unsupported. |
| Audio and video | Signature recognition and installed GStreamer codecs. Authenticated ranges are read on demand. A corrupt later segment can be reported after playback starts. |

See the [build and test matrix](BUILD.md) and [French user guide](../README.fr.md).
