#!/usr/bin/env bash
# apt.sh DEBS_DIR REPO_DIR [publish]
# Builds a signed apt repository (suite "stable", component "main", amd64 + arm64)
# and uploads it to Cloudflare R2, served as https://apt.thalius.ai.
# Without the signing key or R2 secrets it builds an unsigned copy and stops.
set -euo pipefail
debs="$1"; repo="$2"; mode="${3:-}"
rm -rf "$repo"; mkdir -p "$repo/pool/main/h/hippo"
cp "$debs"/*.deb "$repo/pool/main/h/hippo/"

cd "$repo"
for arch in amd64 arm64; do
  dir="dists/stable/main/binary-$arch"
  mkdir -p "$dir"
  apt-ftparchive --arch "$arch" packages pool > "$dir/Packages"
  gzip -9nk "$dir/Packages"
done
apt-ftparchive \
  -o APT::FTPArchive::Release::Origin="Thalius" \
  -o APT::FTPArchive::Release::Label="hippo" \
  -o APT::FTPArchive::Release::Suite="stable" \
  -o APT::FTPArchive::Release::Codename="stable" \
  -o APT::FTPArchive::Release::Architectures="amd64 arm64" \
  -o APT::FTPArchive::Release::Components="main" \
  release dists/stable > dists/stable/Release

if [ -z "${APT_GPG_KEY:-}" ]; then
  echo "APT_GPG_KEY not set: repository built unsigned in $repo, not published."
  exit 0
fi
export GNUPGHOME="$(mktemp -d)"
echo "$APT_GPG_KEY" | gpg --batch --import
key="$(gpg --batch --list-secret-keys --with-colons | awk -F: '/^fpr/ {print $10; exit}')"
gpg --batch --yes --default-key "$key" --clearsign -o dists/stable/InRelease dists/stable/Release
gpg --batch --yes --default-key "$key" -abs -o dists/stable/Release.gpg dists/stable/Release
gpg --batch --export "$key" > hippo.gpg            # binary keyring for Signed-By
gpg --batch --armor --export "$key" > hippo.asc
rm -rf "$GNUPGHOME"

if [ "$mode" != "publish" ]; then exit 0; fi
if [ -z "${R2_ACCOUNT_ID:-}" ] || [ -z "${R2_BUCKET:-}" ] || [ -z "${R2_ACCESS_KEY_ID:-}" ] || [ -z "${R2_SECRET_ACCESS_KEY:-}" ]; then
  echo "R2 secrets not set: signed repository built in $repo, not uploaded."
  exit 0
fi
export AWS_ACCESS_KEY_ID="$R2_ACCESS_KEY_ID" AWS_SECRET_ACCESS_KEY="$R2_SECRET_ACCESS_KEY" AWS_DEFAULT_REGION=auto
endpoint="https://${R2_ACCOUNT_ID}.r2.cloudflarestorage.com"
# Packages first, then the indexes that point at them, so apt never sees a missing file.
aws s3 sync pool "s3://$R2_BUCKET/pool" --endpoint-url "$endpoint"
aws s3 sync . "s3://$R2_BUCKET" --endpoint-url "$endpoint" --exclude "pool/*" --delete
