# Security policy

## Reporting privately / Signaler une faille

Use the repository's **Security → Report a vulnerability** option when enabled. Follow [GitHub's private reporting instructions](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/report-privately). If the option is missing, ask the maintainers for a private channel in a public issue without giving technical details. Never attach real files, keyrings, password exports, passwords, memory dumps or identifiable logs.

Merci de signaler les problèmes de sécurité en privé depuis l’onglet **Security** de GitHub. Si cette option est absente, demandez un canal confidentiel sans publier de détails. Utilisez uniquement des données fictives.

Include the app version, Linux distribution, kernel, desktop session, expected behavior, observed impact and a minimal reproduction with disposable data. Coordinated disclosure is appreciated. The current development branch and latest 1.0.x release are the maintenance targets. Older releases should be upgraded after checking backups. No response deadline or bounty is promised.

## What Gen-Cypher Desktop assumes

You trust the software you installed, the Linux kernel, the current user account, the graphical session, the hardware and the libraries that process your files. Build or install from a trusted source, apply system updates and use disk encryption. Prefer a trusted Wayland session. Review **Sécurité** before handling sensitive files.

| Boundary | Protection | Residual risk |
| --- | --- | --- |
| Locked TPM keyring | Private data directory, password-derived material and a device-bound TPM factor | Someone with account access can copy, remove or roll back the file. A lost TPM or forgotten password requires a separate export. |
| Locked Linux keyring | Passphrase and per-keyring random factor in the desktop Secret Service | A compromised login session can expose the factor. Loss of the collection requires a portable export. |
| Locked profile | Pattern, per-profile Secret Service factor and encrypted catalog | The existence, code, size and timestamps of a profile remain observable. This protects the index only. Original files and operating system history remain outside it. |
| Portable recovery | Password-encrypted single key, keyring or profile snapshot, fresh salt and readback verification | Portable copies can be guessed offline. A weak password or a copy kept with its password defeats the recovery boundary. |
| Unlocked session | Separate Rust engine, native password entry, bounded IPC, explicit lock and inactivity timeout | A compromised desktop or privileged process can capture input or output. An authorized action can disclose plaintext while unlocked. |
| Viewing | An isolated process receives verified content in memory after sandbox initialization. No intentional plaintext output file. | Desktop services, codecs, the GPU, screenshots, swap and hibernation may preserve information. Streaming verifies requested segments on demand. |
| Replacement and restoration | Staged output, verification, identity checks and no overwrite of existing destinations | A batch can partially complete. A concurrent writer under the same user may still interfere. Removing a name cannot securely erase data, backups, drive remnants or snapshots. |

## Network indicator boundary

The native GTK indicator reports direct network restrictions on Gen-Cypher Desktop and its descendants. It relies on successful installation of a synchronized [Linux seccomp filter](https://docs.kernel.org/userspace-api/seccomp_filter.html) before the application creates children, local refusal checks, process observations and protected startup of the engine and viewer. The browser preview has no authority over the native control. No ping, DNS request or connection attempt is used to establish status.

A green reading is scoped to direct socket creation and the [checks detailed in the architecture](docs/ARCHITECTURE.md). It is a sampled local observation. It cannot certify disconnection, prevent a compromised desktop from forwarding data or exclude every already-open or subsequently received descriptor. [Unix-domain sockets](https://man7.org/linux/man-pages/man7/unix.7.html) permit local IPC and descriptor transfer. D-Bus, the compositor, audio, Secret Service, polkit, remote filesystems and synchronized folders remain outside the guarantee. The indicator turns amber if the desktop cannot verify WebKit coverage, observes an unexpected socket, cannot inspect descriptors or starts an external TPM authorization request.

## Key handling and storage

Gen-Cypher Desktop checks the application directory, the instance lock and the open file descriptor of each local catalog. It rejects symlinks, non-regular catalog files, additional hard links, foreign owners and group or other access to local catalog files. These checks do not protect against a process controlling the same account. Portable recovery files can also be imported from removable media with different permission semantics.

- gen-cypher 7.0.0 provides XGEN for files and catalog encryption. Its Vault seals individual keys internally with XChaCha20-Poly1305. The [bundled extension](vendor/gen-cypher/README.md) exposes both XGEN lengths through distinct Vault usages. Key lengths and round-trip tests are insufficient to establish a cryptographic security level.
- Password processing uses Argon2id v1.3, a fresh 16-byte salt, 256 MiB, three passes and four lanes. See [RFC 9106](https://www.rfc-editor.org/rfc/rfc9106.html#section-4). Choose independent, long passphrases. The minimum for new passwords is 12 characters with a maximum of 1,024 UTF-8 bytes.
- The TPM protects an extra factor for a TPM keyring. A portable export deliberately works without that TPM. Local files expose format, salt, public identifiers, sizes and TPM object metadata. Encrypted output names retain the original file name.
- A Linux keyring and each profile have separate random 32-byte factors. The engine requests [Secret Service](https://specifications.freedesktop.org/secret-service/latest/) via libsecret, uses opaque attributes, reads back a new factor at enrollment and fails closed on a missing factor. The service and other software running in the same login session form part of the trust boundary. A desktop factor has no hardware isolation guarantee.
- The optional [polkit](https://www.freedesktop.org/software/polkit/docs/latest/pkexec.1.html) action requires explicit native confirmation. On supported systems the user service manager runs a fixed request for group `tss` for the current OS user. The request has no file or key inputs. This changes device access for the whole account on subsequent login. TPM catalogs cannot fall back to a desktop factor. The app itself runs as the normal user.
- The native 4 × 4 pattern uses 8–16 distinct points, confirmed on creation and processed by Argon2id with the same parameters as passwords. Prefer a long unpredictable pattern and avoid visible gestures in public. After three authentication failures the engine imposes a per-profile delay, capped at 60 seconds. Restarting resets this delay. It provides no offline rate limiting. A person with the factor and catalog can attempt offline guesses. Pattern changes cannot invalidate older copied catalogs and their corresponding secrets.
- A locked view shows opaque profile codes. The unlocked UI and GTK chooser necessarily handle metadata. WebKit receives names, groups, sizes and status. A profile export contains no original absolute paths, file contents or key material. Imported references require explicit local selection. Matching a name by itself cannot authenticate a document. The same account can delete or roll back an encrypted catalog.
- Password and pattern transit pages are locked and cleared. The engine clears sensitive buffers under its control. The launcher requests `MemorySwapMax=0` on a user systemd scope when available. Check the effective status. Third-party allocations and every copy of a secret cannot be proven erased.
- **Ctrl+L** cancels active work at the next cancellation point and drops the open profile, queue and keyring, closing the viewer. Progress and media playback can keep the session active. Desktop lock and sleep notifications depend on the session. Lock manually before leaving. Save temporary keys first.
- The viewer requires [Landlock ABI 8](https://docs.kernel.org/userspace-api/landlock.html) and syscall restrictions. Preview refuses to continue when required isolation cannot be installed. Keep the kernel and document/media libraries patched. Treat unfamiliar documents as untrusted.

## Assurance

The repository contains functional, failure-path and integration tests. No independent audit, penetration test, formal proof or certification accompanies this release. A hostile kernel, administrator, compromised user session or faulty hardware is outside the protection boundary. See [architecture](docs/ARCHITECTURE.md) and [recovery instructions](SUPPORT.md).
