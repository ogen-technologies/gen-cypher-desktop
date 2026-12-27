# gen-cypher Rust core

This directory contains a source snapshot of gen-cypher 7.0.0, from the Rust package at revision `b3ec796421adc8015591e41aae50ec25d99f07ac`. The upstream Rust and package manifests declare ISC, and the package identifies 0G3NS3C as author. The included [ISC notice](LICENSE) records that attribution. No private checkout or registry is required.

## Local integration changes

- The Cargo manifest describes a library only. Workspace members, binaries, development dependencies, standalone test targets and upstream profiles are excluded. The desktop disables default features, including legacy raw provisioning. Some upstream test modules remain in the snapshot. The application tests exercise the production library as a dependency.
- Upstream XGEN accepts 32- and 64-byte material. The original Vault exposed XGEN file operations only for `XgenK512`. Gen-Cypher Desktop adds the distinct `XgenK256` usage with identifier `0x80`, a 32-byte material length and matching usage decoding in `src/vault.rs`. Vault file operations accept those two usages. `src/vault_protocol.rs` allows both for the public key fingerprint. Existing usage identifiers remain unchanged.
- The application generates the selected length inside the Vault. It never pads, truncates or exports a raw user key to adapt the size. The XGEN primitive and file codec are unchanged. This extension belongs to the bundled snapshot. External Vault implementations need explicit support for the new usage.
- For multi-key files, `src/vault.rs` also provides `wrap_new_file_key` and `open_file_key`. They accept two to eight XGEN handles in application-defined order. The first is the primary key, all others are XGEN subkeys. They bind the desktop v2 file header through associated data. A fresh 64-byte file key stays inside the Vault API. These helpers use the existing XGEN codec and do not change the portable key format. See the [desktop format](../../docs/ARCHITECTURE.md#file-operations).

## Updating

Review upstream licensing and provenance first. Compare the Rust library source against the recorded revision, then reconcile the local usage identifiers, including any new upstream assignments. Update `Cargo.lock` deliberately. Check compatibility with previously exported keys before accepting a new snapshot.

From this directory, verify the integrated Rust files with `sha256sum --check SHA256SUMS`. After a reviewed update, regenerate with `LC_ALL=C sha256sum src/*.rs > SHA256SUMS` under a C locale. The hashes describe the distributed sources including local modifications. They cannot establish who published them.

Run the [application tests](../../docs/BUILD.md) from the root, including the TPM simulator, mixed keyrings, legacy interoperability and both key sizes.
