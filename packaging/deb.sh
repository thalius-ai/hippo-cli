#!/usr/bin/env bash
# deb.sh VERSION DIST_DIR OUT_DIR
# Builds hippo_VERSION_{amd64,arm64}.deb from the Linux archives (static musl binaries,
# so the only dependency is none: works on Debian 11+ and Ubuntu 22.04+).
set -euo pipefail
version="$1"; dist="$2"; out="$3"
mkdir -p "$out"
deb_version="${version//-/\~}"   # 0.2.0-rc.1 -> 0.2.0~rc.1 sorts before 0.2.0

for pair in "linux-x64:amd64" "linux-arm64:arm64"; do
  platform="${pair%%:*}"; arch="${pair##*:}"
  work="$(mktemp -d)"
  tar -C "$work" -xzf "$dist/hippo-$version-$platform.tar.gz"
  src="$work/hippo-$version-$platform"
  pkg="$work/pkg"
  install -D -m 0755 "$src/hippo" "$pkg/usr/bin/hippo"
  install -D -m 0644 "$src/completions/hippo.bash" "$pkg/usr/share/bash-completion/completions/hippo"
  install -D -m 0644 "$src/completions/_hippo" "$pkg/usr/share/zsh/vendor-completions/_hippo"
  install -D -m 0644 "$src/completions/hippo.fish" "$pkg/usr/share/fish/vendor_completions.d/hippo.fish"
  for page in "$src"/man/*.1; do
    install -D -m 0644 "$page" "$pkg/usr/share/man/man1/$(basename "$page")"
    gzip -9n "$pkg/usr/share/man/man1/$(basename "$page")"
  done
  install -D -m 0644 "$src/README.md" "$pkg/usr/share/doc/hippo/README.md"
  install -D -m 0644 "$src/LICENSE" "$pkg/usr/share/doc/hippo/copyright"
  size="$(du -sk "$pkg/usr" | cut -f1)"
  mkdir -p "$pkg/DEBIAN"
  cat > "$pkg/DEBIAN/control" <<EOF
Package: hippo
Version: $deb_version
Architecture: $arch
Maintainer: Thalius AI AB <developers@thalius.ai>
Installed-Size: $size
Section: utils
Priority: optional
Homepage: https://www.thalius.ai/developers
Description: Hippocampus in your terminal
 hippo is the command-line client for Hippocampus: sign in, search your
 workspace's documents, import files and browse folders, from scripts or
 in the full-screen hippo cli app.
EOF
  dpkg-deb --root-owner-group --build "$pkg" "$out/hippo_${deb_version}_${arch}.deb"
done
ls -l "$out"
