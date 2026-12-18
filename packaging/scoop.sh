#!/usr/bin/env bash
# scoop.sh VERSION DIST_DIR [publish]
# Writes bucket/hippo.json for the Scoop bucket thalius-ai/scoop-bucket from
# DIST_DIR/hippo-VERSION-windows-x64.zip. Without "publish" it only prints the manifest.
# With "publish" it pushes the manifest with the bucket's deploy key (secret
# SCOOP_BUCKET_SSH_KEY); without the key it prints the manifest and stops.
set -euo pipefail
version="$1"; dist="$2"; mode="${3:-}"
name="hippo-$version-windows-x64"
zip="$dist/$name.zip"
[ -f "$zip" ] || { echo "missing $zip" >&2; exit 1; }
hash="$(sha256sum "$zip" | cut -d" " -f1)"
repo="https://github.com/thalius-ai/hippo-cli"

manifest="$(cat <<EOF
{
    "version": "$version",
    "description": "Hippocampus in your terminal: search, import and browse your documents",
    "homepage": "https://www.thalius.ai/developers",
    "license": "MIT",
    "architecture": {
        "64bit": {
            "url": "$repo/releases/download/v$version/$name.zip",
            "hash": "$hash",
            "extract_dir": "$name"
        }
    },
    "bin": "hippo.exe",
    "notes": "PowerShell completions: add '. \"\$dir\\\\completions\\\\hippo.ps1\"' to your \$PROFILE.",
    "checkver": {
        "github": "$repo"
    },
    "autoupdate": {
        "architecture": {
            "64bit": {
                "url": "$repo/releases/download/v\$version/hippo-\$version-windows-x64.zip",
                "extract_dir": "hippo-\$version-windows-x64"
            }
        },
        "hash": {
            "url": "$repo/releases/download/v\$version/SHA256SUMS"
        }
    }
}
EOF
)"

if [ "$mode" != publish ]; then
  echo "$manifest"
  exit 0
fi
if [ -z "${SCOOP_BUCKET_SSH_KEY:-}" ]; then
  echo "SCOOP_BUCKET_SSH_KEY not set: manifest not pushed."
  echo "$manifest"
  exit 0
fi
keyfile="$(mktemp)"
trap 'rm -f "$keyfile"' EXIT
printf '%s\n' "$SCOOP_BUCKET_SSH_KEY" > "$keyfile"
chmod 600 "$keyfile"
export GIT_SSH_COMMAND="ssh -i $keyfile -o IdentitiesOnly=yes -o StrictHostKeyChecking=accept-new"
work="$(mktemp -d)"
git clone --depth 1 git@github.com:thalius-ai/scoop-bucket.git "$work"
mkdir -p "$work/bucket"
echo "$manifest" > "$work/bucket/hippo.json"
cd "$work"
git config user.name "hippo release"
git config user.email "support@thalius.ai"
git add bucket/hippo.json
git commit -m "hippo $version"
git push origin HEAD
