#!/usr/bin/env bash
# archive.sh VERSION BINS_DIR OUT_DIR
# Makes hippo-VERSION-<platform>.tar.gz with the binary, completions, man page, README and LICENSE.
# The first binary that runs on this machine generates the completions and the man page.
set -euo pipefail
version="$1"; bins="$2"; out="$3"
root="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "$out"

gen="$(mktemp -d)"
host_bin=""
for b in "$bins/macos-universal/hippo" "$bins/bin-linux-x64/hippo" "$bins/bin-linux-arm64/hippo"; do
  if "$b" --version >/dev/null 2>&1; then host_bin="$b"; break; fi
done
[ -n "$host_bin" ] || { echo "no binary runs on this machine" >&2; exit 1; }
mkdir -p "$gen/completions" "$gen/man"
"$host_bin" completions bash > "$gen/completions/hippo.bash"
"$host_bin" completions zsh  > "$gen/completions/_hippo"
"$host_bin" completions fish > "$gen/completions/hippo.fish"
"$host_bin" man > "$gen/man/hippo.1"

for platform in macos-universal linux-x64 linux-arm64; do
  src="$bins/$platform/hippo"
  [ "$platform" != macos-universal ] && src="$bins/bin-$platform/hippo"
  name="hippo-$version-$platform"
  stage="$(mktemp -d)/$name"
  mkdir -p "$stage"
  install -m 0755 "$src" "$stage/hippo"
  cp -R "$gen/completions" "$gen/man" "$stage/"
  cp "$root/README.md" "$root/LICENSE" "$stage/"
  tar -C "$(dirname "$stage")" -czf "$out/$name.tar.gz" "$name"
done
cp "$root/packaging/install.sh" "$out/install.sh"
ls -l "$out"
