#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
umask 022
arch=$(dpkg --print-architecture)
[[ "$arch" == amd64 ]] || { echo "Paquet prévu pour Ubuntu amd64." >&2; exit 1; }
version=$(node -p "require('./package.json').version")
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
maintainer="${GEN_CYPHER_DESKTOP_MAINTAINER:-Gen-Cypher Desktop <gen-cypher-desktop@localhost>}"
identity='^[^<>]+ <[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+>$'
if [[ "$maintainer" =~ [[:cntrl:]] || ! "$maintainer" =~ $identity ]]; then
    echo "GEN_CYPHER_DESKTOP_MAINTAINER must be a single Name <email> line." >&2
    exit 1
fi
grep -Fxq "version = \"$version\"" Cargo.toml
# Avoid embedding the builder's home and registry paths in panic locations.
# Cargo's encoded form also preserves workspaces containing spaces.
if [[ -z "${CARGO_ENCODED_RUSTFLAGS:-}" && -z "${RUSTFLAGS:-}" ]]; then
    export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"$'\x1f'"--remap-path-prefix=$PWD=/gen-cypher-desktop"
fi
export SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-0}"
cargo build --release --locked
stage=$(mktemp -d "$PWD/target/deb.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
pkg="gen-cypher-desktop_${version}_${arch}.deb"
doc="$stage/usr/share/doc/gen-cypher-desktop"
mkdir -p "$stage/DEBIAN" "$doc" release
install -Dm755 target/release/gen-cypher-desktop "$stage/usr/lib/gen-cypher-desktop/gen-cypher-desktop"
install -Dm755 scripts/gen-cypher-desktop "$stage/usr/bin/gen-cypher-desktop"
install -Dm644 scripts/com.ogen.GenCypherDesktop.desktop "$stage/usr/share/applications/com.ogen.GenCypherDesktop.desktop"
install -Dm644 ui/gen-cypher.svg "$stage/usr/share/icons/hicolor/scalable/apps/com.ogen.GenCypherDesktop.svg"
install -m644 README.md README.fr.md SECURITY.md SUPPORT.md CHANGELOG.md LICENSE THIRD_PARTY.md "$doc"
install -d "$doc/docs/images"
install -m644 docs/{BUILD,ARCHITECTURE,CONTROLES.fr,RELEASING}.md "$doc/docs/"
install -m644 docs/images/{desktop,create-key,keys,rings,library,organize,decrypt,recovery}.png "$doc/docs/images/"
install -m644 CONTRIBUTING.md CODE_OF_CONDUCT.md "$doc/"
install -Dm644 vendor/gen-cypher/LICENSE "$doc/vendor/gen-cypher/LICENSE"
install -Dm644 vendor/gen-cypher/README.md "$doc/vendor/gen-cypher/README.md"
install -Dm644 ui/gen-cypher.svg "$doc/ui/gen-cypher.svg"
for font in dm-sans manrope; do
    install -Dm644 "ui/assets/fonts/$font/LICENSE" "$doc/ui/assets/fonts/$font/LICENSE"
done
install -Dm644 ui/assets/icons/LICENSE "$doc/ui/assets/icons/LICENSE"
install -m644 node_modules/vue/LICENSE "$doc/LICENSE-vue"
cargo metadata --format-version 1 --locked --offline --filter-platform x86_64-unknown-linux-gnu | node scripts/notices.mjs "$doc/copyright"
size=$(du -sk "$stage/usr" | cut -f1)
cat > "$stage/DEBIAN/control" <<CONTROL
Package: gen-cypher-desktop
Version: $version
Architecture: $arch
Replaces: krypted-desktop (<= 1.0.0), krypted (<= 0.1.0)
Conflicts: krypted-desktop (<= 1.0.0), krypted (<= 0.1.0)
Section: utils
Priority: optional
Installed-Size: $size
Maintainer: $maintainer
Depends: libc6 (>= 2.39), libgcc-s1, libgtk-4-1 (>= 4.12), libwebkitgtk-6.0-4, libjavascriptcoregtk-6.0-1, libglib2.0-0t64, libpoppler-glib8t64, libcairo2, librsvg2-common, libgstreamer1.0-0, libgstreamer-plugins-base1.0-0, gstreamer1.0-plugins-base, gstreamer1.0-plugins-good, gstreamer1.0-libav, libtss2-esys-3.0.2-0t64, libtss2-mu-4.0.1-0t64, libtss2-tctildr0t64, libtss2-tcti-device0t64, libseccomp2, libsecret-1-0
Recommends: systemd, gnome-keyring | org.freedesktop.secrets, pkexec, adduser
Description: Chiffrement local de fichiers avec XGEN
 Profils et groupes chiffrés, trousseaux TPM ou Linux, sauvegardes portables
 et consultation en mémoire.
 L'aperçu utilise Landlock ABI 8.
CONTROL
dpkg-deb --build --root-owner-group "$stage" "release/$pkg"
install -Dm755 scripts/gen-cypher-desktop release/bin/gen-cypher-desktop
install -Dm755 target/release/gen-cypher-desktop release/bin/gen-cypher-desktop-bin
install -m644 "$doc/copyright" release/NOTICES
(cd release && sha256sum bin/gen-cypher-desktop bin/gen-cypher-desktop-bin "$pkg" NOTICES > SHA256SUMS && sha256sum --check SHA256SUMS)
