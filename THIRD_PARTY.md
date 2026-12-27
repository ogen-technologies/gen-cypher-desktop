# Licensing and attribution

Gen-Cypher Desktop application code, its original artwork and the documentation are distributed under [GPL-3.0-or-later](LICENSE). The following components keep their own terms.

| Component | Origin and license |
| --- | --- |
| gen-cypher Rust library 7.0.0 | 0G3NS3C, [ISC](vendor/gen-cypher/LICENSE). See [snapshot and local Vault changes](vendor/gen-cypher/README.md). |
| Vue 3 and Vue runtime packages | Vue contributors, MIT. The release includes the notices from the installed packages. |
| Lucide icon paths and Feather contributions | [ISC and MIT](ui/assets/icons/LICENSE) |
| DM Sans | [SIL Open Font License 1.1](ui/assets/fonts/dm-sans/LICENSE) |
| Manrope | [SIL Open Font License 1.1](ui/assets/fonts/manrope/LICENSE) |

The desktop interface follows the visual conventions of gen-uix. The public source contains independent application components and the licensed assets credited above. The private gen-uix implementation is excluded.

`Cargo.lock` and `package-lock.json` record dependency versions. The package build uses `scripts/notices.mjs` to gather Rust dependency notices for the target, Vue runtime license text and asset licenses in `release/NOTICES`. The installed copy is `/usr/share/doc/gen-cypher-desktop/copyright`. The original source includes the vendored ISC notice.

GTK, WebKitGTK, GLib, GStreamer and its plugins, Poppler, Cairo, the TPM2 software stack, libsecret, libseccomp and other system libraries are provided by the operating system. Consult the corresponding distribution packages for their licenses, sources and codec availability. Distribute the corresponding source and notices alongside any binary release under the terms applicable to each component.
