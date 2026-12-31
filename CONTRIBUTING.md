# Contributing to Gen-Cypher Desktop

French and English contributions are welcome. Read the [code of conduct](CODE_OF_CONDUCT.md) and [security policy](SECURITY.md). Use private reporting for potential vulnerabilities. For non-sensitive problems, describe the task, observed result and a minimal example using invented data.

## Development

1. Follow [BUILD.md](docs/BUILD.md) and create a topic branch. Keep changes focused and retain both lockfiles.
2. Run `npm run desktop` for real behavior. `npm run dev` previews the UI without access to files or keys. Keep user-facing text in French and check keyboard access, small windows and clear focus indicators.
3. Add a regression test for changes affecting file publication, recovery, key sizes or window behavior. Use disposable files and the TPM simulator. Document any changes to the [format or process boundaries](docs/ARCHITECTURE.md).
4. Run formatting, Clippy, Rust tests, `npm run release` and `npm test` as described in the [test matrix](docs/BUILD.md). List any skipped tests. Check that the source archive contains every intended public file. Update `scripts/source-release.sh` for new tracked files.
5. Review the diff, generated screenshots and dependency licenses before opening a pull request. Never commit your own backups, keyrings, private libraries, file paths or sensitive logs.

## Documentation and screenshots

Keep [English](README.md) and [French](README.fr.md) introductions concise. Update the [English](docs/GUIDE.md) and [French](docs/GUIDE.fr.md) guides for detailed workflows. Use the actual French button labels in both languages. Follow the [screenshot procedure](docs/BUILD.md#update-guide-screenshots) with the disposable test data. Run `npm run verify:docs` before submitting documentation changes.

## Design constraints

- Keep file encryption in gen-cypher XGEN and key sealing inside its Vault. Document any change to the bundled snapshot, including provenance, usage compatibility and the checksum list.
- Preserve the native password, confirmation and file dialogs. A page action cannot authorize destructive work on its own. Keep secrets, filesystem paths and plaintext out of WebKit.
- Preserve readable older formats or provide a tested recovery path. Include failure cases, cancellation and exports for both key lengths.
- Test new preview formats in the isolated viewer. Fail closed if its sandbox cannot be established.
- The private gen-uix package stays outside this distribution. Application components use the local foundation and independently licensed assets.

By contributing, you agree to distribute your original work under GPL-3.0-or-later. Retain the original attribution and terms for third-party components. Read [THIRD_PARTY.md](THIRD_PARTY.md) before introducing assets or dependencies.
