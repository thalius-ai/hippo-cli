#!/usr/bin/env bash
# npm.sh VERSION DIST_DIR OUT_DIR [publish]
# Builds @thalius/hippo (a small launcher, no install scripts, no dependencies)
# and one package per platform holding the binary, linked as optionalDependencies.
set -euo pipefail
version="$1"; dist="$2"; out="$3"; mode="${4:-}"
root="$(cd "$(dirname "$0")/.." && pwd)"
rm -rf "$out"; mkdir -p "$out"

# npm platform package -> release archive
declare -A platforms=(
  [darwin-arm64]=macos-universal
  [darwin-x64]=macos-universal
  [linux-x64]=linux-x64
  [linux-arm64]=linux-arm64
)

optional=""
for p in darwin-arm64 darwin-x64 linux-x64 linux-arm64; do
  os="${p%-*}"; cpu="${p#*-}"
  pkg="$out/hippo-$p"
  mkdir -p "$pkg/bin"
  tar -xzf "$dist/hippo-$version-${platforms[$p]}.tar.gz" -C "$pkg" --strip-components 1 "hippo-$version-${platforms[$p]}/hippo"
  mv "$pkg/hippo" "$pkg/bin/hippo"; chmod 0755 "$pkg/bin/hippo"
  cp "$root/LICENSE" "$pkg/"
  cat > "$pkg/package.json" <<EOF
{
  "name": "@thalius/hippo-$p",
  "version": "$version",
  "description": "hippo binary for $p. Install @thalius/hippo instead.",
  "license": "MIT",
  "repository": { "type": "git", "url": "git+https://github.com/thalius-ai/hippo-cli.git" },
  "os": ["$os"],
  "cpu": ["$cpu"],
  "files": ["bin/hippo", "LICENSE"]
}
EOF
  optional="$optional\"@thalius/hippo-$p\": \"$version\","
done

main="$out/hippo"
mkdir -p "$main/bin"
cp "$root/packaging/npm/hippo/bin/hippo.js" "$main/bin/hippo.js"
cp "$root/README.md" "$root/LICENSE" "$main/"
mkdir -p "$main/man"
tar -xzf "$dist/hippo-$version-linux-x64.tar.gz" -C "$main/man" --strip-components 2 "hippo-$version-linux-x64/man"
man_list="$(cd "$main" && ls man/*.1 | sed 's#.*#"./&"#' | paste -sd, -)"
cat > "$main/package.json" <<EOF
{
  "name": "@thalius/hippo",
  "version": "$version",
  "description": "Hippocampus in your terminal: search, import and browse your workspace's documents",
  "license": "MIT",
  "homepage": "https://www.thalius.ai/developers",
  "repository": { "type": "git", "url": "git+https://github.com/thalius-ai/hippo-cli.git" },
  "bin": { "hippo": "bin/hippo.js" },
  "files": ["bin/hippo.js", "man", "README.md", "LICENSE"],
  "man": [${man_list}],
  "engines": { "node": ">=18" },
  "os": ["darwin", "linux"],
  "optionalDependencies": { ${optional%,} }
}
EOF

if [ "$mode" = "publish" ]; then
  # Trusted publishing (OIDC): the workflow's id-token proves where it ran; no npm token is stored.
  # Staged: each version waits on npmjs.com until a maintainer approves it with 2FA
  # (the trusted publishers allow `npm stage publish` only). Platform packages first.
  for p in darwin-arm64 darwin-x64 linux-x64 linux-arm64; do
    (cd "$out/hippo-$p" && npm stage publish --provenance --access public)
  done
  (cd "$main" && npm stage publish --provenance --access public)
else
  for d in "$out"/*/; do (cd "$d" && npm pack --dry-run >/dev/null); done
  echo "npm packages built in $out (not published)."
fi
