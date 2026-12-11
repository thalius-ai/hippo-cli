#!/bin/sh
# hippo installer for macOS and Linux:
#   curl -fsSL https://github.com/thalius-ai/hippo-apps/releases/latest/download/install.sh | sh
# Downloads the release archive, checks its SHA-256 against SHA256SUMS, and installs
# to ~/.local/bin (or $HIPPO_INSTALL_DIR). Nothing runs as root.
set -eu

repo="thalius-ai/hippo-apps"
version="${HIPPO_VERSION:-latest}"
dir="${HIPPO_INSTALL_DIR:-$HOME/.local/bin}"

case "$(uname -s)" in
  Darwin) platform="macos-universal" ;;
  Linux)
    case "$(uname -m)" in
      x86_64|amd64) platform="linux-x64" ;;
      aarch64|arm64) platform="linux-arm64" ;;
      *) echo "hippo: $(uname -m) is not supported" >&2; exit 1 ;;
    esac ;;
  *) echo "hippo: $(uname -s) is not supported" >&2; exit 1 ;;
esac

if [ "$version" = "latest" ]; then
  version="$(curl -fsSL "https://api.github.com/repos/$repo/releases/latest" | sed -n 's/.*"tag_name": *"v\{0,1\}\([^"]*\)".*/\1/p' | head -1)"
fi
[ -n "$version" ] || { echo "hippo: could not find the latest version" >&2; exit 1; }

name="hippo-$version-$platform"
base="https://github.com/$repo/releases/download/v$version"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

echo "Downloading hippo $version for $platform…"
curl -fsSL "$base/$name.tar.gz" -o "$tmp/$name.tar.gz"
curl -fsSL "$base/SHA256SUMS" -o "$tmp/SHA256SUMS"
expected="$(grep " $name.tar.gz\$" "$tmp/SHA256SUMS" | cut -d' ' -f1)"
if command -v sha256sum >/dev/null 2>&1; then actual="$(sha256sum "$tmp/$name.tar.gz" | cut -d' ' -f1)"
else actual="$(shasum -a 256 "$tmp/$name.tar.gz" | cut -d' ' -f1)"; fi
[ -n "$expected" ] && [ "$expected" = "$actual" ] || { echo "hippo: checksum mismatch, not installing" >&2; exit 1; }

tar -xzf "$tmp/$name.tar.gz" -C "$tmp"
mkdir -p "$dir"
install -m 0755 "$tmp/$name/hippo" "$dir/hippo"
echo "Installed $dir/hippo"
case ":$PATH:" in
  *":$dir:"*) ;;
  *) echo "Add $dir to your PATH, e.g.: echo 'export PATH=\"$dir:\$PATH\"' >> ~/.profile" ;;
esac
echo "Next: hippo login"
