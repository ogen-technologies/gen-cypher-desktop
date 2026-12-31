# Maintainer checklist

## Before making the repository public

- Use the repository name **gen-cypher-desktop** and a clean history containing only public source. Review staged content and the full history for credentials, personal paths, real screenshots, build outputs and private kit code. Never publish a private development checkout indiscriminately.
- Verify rights and attribution for the bundled gen-cypher snapshot. The upstream manifests indicate ISC and name 0G3NS3C. The ISC notice here records that metadata because the supplied snapshot lacked a standalone license text. Confirm the copyright line with the rights holder before the first public distribution.
- Verify [third-party notices](../THIRD_PARTY.md), the application license and the public maintainer identity. Set `GEN_CYPHER_DESKTOP_MAINTAINER` to an approved public `Name <email>` before building for a package archive. The local default is `Gen-Cypher Desktop <gen-cypher-desktop@localhost>`. The build never reads a personal address from your Git configuration. Changing this value requires a rebuild and new checksums.
- Enable [private vulnerability reporting](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/report-privately) and verify that the report button is visible to outside contributors. Review the policy, protect the default branch and require passing CI before merges. Review workflow permissions and [GitHub Actions hardening](https://docs.github.com/en/actions/reference/security/secure-use). The workflow uses read-only repository access. It cannot publish a release.

## Build a candidate

1. Start from a reviewed clean checkout. Align versions in `Cargo.toml`, `Cargo.lock`, `package.json`, `package-lock.json`, both README files, the user guides and [CHANGELOG.md](../CHANGELOG.md). Run `npm run verify:docs` to check the local documentation before compiling. Check the vendored source checksums and licensing. Inspect any upstream changes to Vault usage IDs.
2. Follow [BUILD.md](BUILD.md). Run the Rust and npm audits with current data. Refresh APT and run `npm run audit:ubuntu` on the release and test hosts. Resolve outstanding security updates before testing the candidate. Build with `npm run release` on Ubuntu x86-64. The source packaging script compares the allowlist with tracked files when run from a Git checkout.
3. Run `npm test` on a Landlock ABI 8 host with Xvfb, Openbox and trusted 0.1.0, 0.1.1 and 0.2.1 executables when available. Inspect skipped cases. Review the [control checklist](CONTROLES.fr.md), including interruption recovery and fresh backup checks for every key before replacement. Verify that the main window and viewer group under one launcher, then pin it, close the app and reopen it from the dock. Test a real TPM and a full Wayland session on a disposable account using synthetic keys and files. Check permission denial, cancellation of the polkit prompt, authorized enrollment and a fresh login. Check the amber indicator during the external request, the return to normal coverage and keyboard access to the network details. Test a locked desktop collection, profile switching, pattern rotation, snapshot restore and explicit relinking. Exercise suspend, lock, wrong credentials, failed preview, mixed backup, restore to a second session, cancellation and collision handling.
4. Install the candidate package on a clean test machine. Check desktop integration, upgrade from the previous package and launch through `gen-cypher-desktop`. Verify that removing the package preserves the test keyrings and profiles. Do not reset a real user's TPM.
5. Inspect the distribution from the source directory. The verifier checks the package names in both README files, local links and section anchors, and the set of referenced screenshots. Open [the English guide](GUIDE.md) and [the French guide](GUIDE.fr.md) from the extracted archive and the installed `/usr/share/doc/gen-cypher-desktop/docs/` directory. Visually compare the images with the running build using synthetic data.

```sh
npm run verify:release
(cd release && sha256sum --check SHA256SUMS)
(cd release/github-v2.2.1 && sha256sum --check SHA256SUMS)
dpkg-deb --info release/gen-cypher-desktop_2.2.1_amd64.deb
dpkg-deb --contents release/gen-cypher-desktop_2.2.1_amd64.deb
tar -tzf release/gen-cypher-desktop-2.2.1.tar.gz
```

Extract the source into an empty directory and rebuild there. Ensure the source, scripts, license text, notices, patched library and lockfiles match the binaries offered. Archive metadata is normalized. Different compiler and system library versions can change the binary.

## Prepare v2.2.1

Use the verified public source tree as the repository root, including the hidden `.github` directory. Keep the `release/` and `target/` directories outside the commit. The repository name is `gen-cypher-desktop`. Use `main` as the default branch and `v2.2.1` as the release tag. The desktop workflow checks version tags against the manifest.

`npm run release` prepares `release/github-v2.2.1/`. Keep it separate from the local launcher files under `release/bin/`. The two checksum lists cover different sets of files.

| File | Purpose |
| --- | --- |
| `RELEASE_NOTES.md` | Copy into the release description under the title **Gen-Cypher Desktop v2.2.1**. Preview the Markdown before publishing. |
| `gen-cypher-desktop_2.2.1_amd64.deb` | Installable package for Ubuntu 26.04, x86-64 |
| `gen-cypher-desktop-2.2.1.tar.gz` | Corresponding source, including the Rust snapshot, lockfiles, scripts and license notices |
| `LICENSE` and `NOTICES` | Application license and dependency notices |
| `DEPENDENCIES.json` | Cargo target metadata, npm lock entries including optional platforms and development tools, assets and declared Debian dependencies |
| `SHA256SUMS` | Integrity checks for the five downloadable files above |

Attach the five listed downloads and `SHA256SUMS` to the [GitHub release](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases). Use the generated source archive for the provided checksum. GitHub’s automatically generated archives can differ. The inventory describes dependency inputs and declared system packages. It does not measure the versions installed on a user's computer.

Run the verifier before signing. Keep signatures separate while building. The verifier rejects unrelated files in the release directory to avoid mixing versions or silently invalidating an existing signature.

## Publication

Tag the reviewed revision with the release version, sign the tag and checksums with the maintainer's release identity, and document verification and key provenance. SHA-256 files alone only check integrity relative to that list. Publish the exact corresponding source archive with the binary package, notices, checksum list, signature and release notes. If offering the standalone launcher, include its matching `gen-cypher-desktop-bin` and notices. State platform, key compatibility, test coverage and any remaining limitations. Download and verify the published artifacts independently.

Keep publishing separate from pull-request checks. No script here creates a remote, pushes Git data, installs a system package or publishes artifacts.
