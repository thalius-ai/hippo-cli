#!/usr/bin/env bash
# homebrew.sh VERSION DIST_DIR
# Writes Formula/hippo.rb for the tap thalius-ai/homebrew-tap and pushes it.
# Pushes with the tap's deploy key (secret HOMEBREW_TAP_SSH_KEY). Without it, only prints the formula.
set -euo pipefail
version="$1"; dist="$2"
base="https://github.com/thalius-ai/hippo-cli/releases/download/v$version"
sha() { sha256sum "$dist/hippo-$version-$1.tar.gz" | cut -d" " -f1; }

formula="$(cat <<EOF
class Hippo < Formula
  desc "Hippocampus in your terminal: search, import and browse your documents"
  homepage "https://www.thalius.ai/developers"
  version "$version"
  license "MIT"

  on_macos do
    url "$base/hippo-$version-macos-universal.tar.gz"
    sha256 "$(sha macos-universal)"
  end

  on_linux do
    on_arm do
      url "$base/hippo-$version-linux-arm64.tar.gz"
      sha256 "$(sha linux-arm64)"
    end
    on_intel do
      url "$base/hippo-$version-linux-x64.tar.gz"
      sha256 "$(sha linux-x64)"
    end
  end

  def install
    bin.install "hippo"
    bash_completion.install "completions/hippo.bash" => "hippo"
    zsh_completion.install "completions/_hippo"
    fish_completion.install "completions/hippo.fish"
    man1.install Dir["man/*.1"]
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/hippo --version")
  end
end
EOF
)"

if [ -z "${TAP_SSH_KEY:-}" ]; then
  echo "HOMEBREW_TAP_SSH_KEY not set: formula not pushed."
  echo "$formula"
  exit 0
fi
keyfile="$(mktemp)"
trap 'rm -f "$keyfile"' EXIT
printf '%s\n' "$TAP_SSH_KEY" > "$keyfile"
chmod 600 "$keyfile"
export GIT_SSH_COMMAND="ssh -i $keyfile -o IdentitiesOnly=yes -o StrictHostKeyChecking=accept-new"
work="$(mktemp -d)"
git clone --depth 1 git@github.com:thalius-ai/homebrew-tap.git "$work"
mkdir -p "$work/Formula"
echo "$formula" > "$work/Formula/hippo.rb"
cd "$work"
git config user.name "hippo release"
git config user.email "support@thalius.ai"
git add Formula/hippo.rb
git commit -m "hippo $version"
git push origin HEAD
