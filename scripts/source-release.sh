#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
umask 022
export LC_ALL=C
version=$(node -p "require('./package.json').version")
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
grep -Fxq "version = \"$version\"" Cargo.toml
name="gen-cypher-desktop-$version"
# Keep the offline guides in the Debian package and source archive identical.
guides=(
    docs/{GUIDE,GUIDE.fr,BUILD,ARCHITECTURE,CONTROLES.fr,RELEASING}.md
    docs/images/{desktop,create-key,keys,colors,rings,session-opening,suspended,multi-rings,open-rings,key-sources,file-keys,copy-confirm}.png
    docs/images/{profiles,profile-removal,group-drag,profile-export,library,organize,decrypt,recovery,viewer-masked,viewer}.png
)
if [[ "${1:-}" == --list-guides ]]; then
    printf '%s\n' "${guides[@]}"
    exit 0
fi

# Keep the distribution independent of untracked files, private packages and build outputs.
files=(
    .editorconfig .gitattributes .gitignore .github/dependabot.yml
    .github/workflows/ci.yml .github/ISSUE_TEMPLATE/{bug,feature}.yml .github/PULL_REQUEST_TEMPLATE.md
    Cargo.toml Cargo.lock build.rs package.json package-lock.json index.html tsconfig.json vite.config.ts
    LICENSE THIRD_PARTY.md README{,.fr}.md CHANGELOG.md SECURITY.md SUPPORT.md CODE_OF_CONDUCT.md CONTRIBUTING.md
    "${guides[@]}"
    native/{access,header,isolation,pattern,secret,selection,shell,tpm,viewer}.c native/{contract,header,selection}.h
    src/{backup_update,backups,batch,clipboard,colors,commands,confirmation,replacement,preflight,projection,recovery,device,engine,envelope,error,files,ipc,isolation,keyrings,keys,main,operation,profile_removal,ring_removal,profiles,protection,session,shell,storage,viewer,workshop}.rs
    scripts/{check_ubuntu.py,com.ogen.GenCypherDesktop.desktop,embed.mjs,gen-cypher-desktop,notices.mjs,package.sh,source-release.sh,verify_release.py}
    tests/{compat.py,display.py,profiles.py,resume.py,selection.py,wayland.py,window.py,linux.test.mjs,ui.test.mjs,profiles-ui.test.mjs,security.test.mjs}
    ui/{App,Atelier,BadgeButton,BadgeColorDialog,FileArt,Icon,KeyBadge,KeyList,KeyringActions,KeyPicker,RingList,OpenRings,LibraryDialog,ProfileNav,ProfileBadge,ProfilePicker}.vue ui/{badgeColors.ts,bridge.ts,main.ts,gen-cypher.svg,_foundation.scss,style.scss}
    ui/{atelier,keyrings}.scss ui/bridge/{client,commands,events}.ts ui/composables/{useBatch,useFileSelection,useGroupDrop,useKeySelection,useKeySearch,useOpenRings}.ts
    ui/components/atelier/{BackupResult,BatchKeyDialog,BatchProgress,BatchSummary,DestinationPicker,FileList,FileRow,KeyFilter,WorkshopHelp}.vue
    ui/components/security/{PausedSession,RecoveryStatus,SecurityStatus,SessionControls,SessionPolicy}.vue
    ui/assets/icons.ts ui/assets/icons/LICENSE ui/assets/fonts/{dm-sans,manrope}/LICENSE
    ui/assets/fonts/dm-sans/dm-sans-{latin,latin-ext}-wght-normal.woff2
    ui/assets/fonts/manrope/manrope-{latin,latin-ext}-wght-normal.woff2
    vendor/gen-cypher/{Cargo.toml,LICENSE,README.md,SHA256SUMS}
)
while read -r hash file; do
    [[ "$hash" =~ ^[a-f0-9]{64}$ && "$file" =~ ^src/[a-z0-9_]+\.rs$ ]]
    files+=("vendor/gen-cypher/$file")
done < vendor/gen-cypher/SHA256SUMS

if [[ "${1:-}" == --list ]]; then
    printf '%s\n' "${files[@]}" | sort
    exit 0
fi
mkdir -p target release
stage=$(mktemp -d "$PWD/target/source.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT

mkdir "$stage/$name"
for file in "${files[@]}"; do
    [[ -f "$file" && "$(realpath -e -- "$file")" == "$PWD/$file" ]] || {
        echo "Missing or non-regular source file: $file" >&2
        exit 1
    }
    mode=644
    if [[ "$file" == scripts/gen-cypher-desktop || "$file" == scripts/*.sh ]]; then mode=755; fi
    install -Dm"$mode" "$file" "$stage/$name/$file"
done
(cd "$stage/$name/vendor/gen-cypher" && sha256sum --quiet --check SHA256SUMS)
if [[ -e .git ]]; then
    # Prevent silent omission of new tracked source, documentation or attribution.
    # Local worktrees may contain reviewed additions pending the first commit.
    # In CI every public source must already be in the index.
    {
        if [[ -n "${CI:-}" ]]; then
            git ls-files --cached
        else
            # A local rename can still have its old path in the index.
            git ls-files --cached | while IFS= read -r path; do
                if [[ -e "$path" || -L "$path" ]]; then printf '%s\n' "$path"; fi
            done
            git ls-files --others --exclude-standard -- "${files[@]}"
        fi
    } | sort > "$stage/tracked"
    printf '%s\n' "${files[@]}" | sort > "$stage/included"
    diff -u "$stage/tracked" "$stage/included"
fi
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@${SOURCE_DATE_EPOCH:-0}" \
    -C "$stage" -cf - "$name" | gzip -n > "$stage/$name.tar.gz"
mv -f -- "$stage/$name.tar.gz" "release/$name.tar.gz"
(
    cd release
    pkg="gen-cypher-desktop_${version}_amd64.deb"
    artifacts=("$name.tar.gz")
    if [[ -f "$pkg" && -f bin/gen-cypher-desktop && -f bin/gen-cypher-desktop-bin && -f NOTICES ]]; then
        artifacts+=("$pkg" bin/gen-cypher-desktop bin/gen-cypher-desktop-bin NOTICES)
    fi
    sha256sum "${artifacts[@]}" > SHA256SUMS
    sha256sum --check SHA256SUMS
)
