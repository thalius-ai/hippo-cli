#!/usr/bin/env bash
# winget.sh VERSION DIST_DIR OUT_DIR
# Writes the three winget manifests for Thalius.Hippo from DIST_DIR/hippo-VERSION-windows-x64.zip
# into OUT_DIR/manifests/t/Thalius/Hippo/VERSION/, the layout of microsoft/winget-pkgs.
# Nothing is submitted: the first submission is by hand (RELEASING.md).
set -euo pipefail
version="$1"; dist="$2"; out="$3"
name="hippo-$version-windows-x64"
zip="$dist/$name.zip"
[ -f "$zip" ] || { echo "missing $zip" >&2; exit 1; }
hash="$(sha256sum "$zip" | cut -d" " -f1 | tr '[:lower:]' '[:upper:]')"
repo="https://github.com/thalius-ai/hippo-cli"
id="Thalius.Hippo"
schema="1.10.0"
dir="$out/manifests/t/Thalius/Hippo/$version"
mkdir -p "$dir"

cat > "$dir/$id.yaml" <<EOF
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.version.$schema.schema.json
PackageIdentifier: $id
PackageVersion: $version
DefaultLocale: en-US
ManifestType: version
ManifestVersion: $schema
EOF

cat > "$dir/$id.installer.yaml" <<EOF
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.installer.$schema.schema.json
PackageIdentifier: $id
PackageVersion: $version
InstallerType: zip
NestedInstallerType: portable
NestedInstallerFiles:
  - RelativeFilePath: $name\\hippo.exe
    PortableCommandAlias: hippo
Commands:
  - hippo
ReleaseDate: $(date -u +%F)
Installers:
  - Architecture: x64
    InstallerUrl: $repo/releases/download/v$version/$name.zip
    InstallerSha256: $hash
ManifestType: installer
ManifestVersion: $schema
EOF

cat > "$dir/$id.locale.en-US.yaml" <<EOF
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.defaultLocale.$schema.schema.json
PackageIdentifier: $id
PackageVersion: $version
PackageLocale: en-US
Publisher: Thalius
PublisherUrl: https://www.thalius.ai
PublisherSupportUrl: $repo/issues
Author: Thalius AI AB
PackageName: hippo
PackageUrl: $repo
License: MIT
LicenseUrl: $repo/blob/main/LICENSE
ShortDescription: "Hippocampus in your terminal: search, import and browse your documents"
Description: "hippo is the command-line client for Hippocampus, your team's shared memory of documents. Search by meaning, ask questions, import files and browse folders, from scripts or in a full-screen app."
Moniker: hippo
Tags:
  - cli
  - documents
  - hippocampus
  - search
ReleaseNotesUrl: $repo/releases/tag/v$version
ManifestType: defaultLocale
ManifestVersion: $schema
EOF

ls -l "$dir"
