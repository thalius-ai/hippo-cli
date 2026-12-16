#!/usr/bin/env bash
# macos-sign.sh BINARY
# Signs the macOS binary with the Developer ID Application certificate and, when an
# app-specific password is set, notarizes it. Skips (exit 0) until the secrets exist.
#
# Secrets: APPLE_DEVID_KEY (PEM private key), APPLE_DEVID_CERT (the .cer from Apple,
# base64), APPLE_TEAM_ID; for notarization also APPLE_ID and APPLE_APP_PASSWORD.
set -euo pipefail
bin="$1"
if [ -z "${APPLE_DEVID_KEY:-}" ] || [ -z "${APPLE_DEVID_CERT:-}" ] || [ -z "${APPLE_TEAM_ID:-}" ]; then
  echo "Apple signing secrets not set: the macOS binary stays unsigned."
  exit 0
fi

umask 077
work="$(mktemp -d)"
kc="$work/sign.keychain-db"
kc_pass="$(openssl rand -hex 24)"
p12_pass="$(openssl rand -hex 16)"
trap 'security delete-keychain "$kc" 2>/dev/null || true; rm -rf "$work"' EXIT

printf '%s\n' "$APPLE_DEVID_KEY" > "$work/key.pem"
printf '%s' "$APPLE_DEVID_CERT" | base64 --decode > "$work/cert.der"
/usr/bin/openssl x509 -inform DER -in "$work/cert.der" -out "$work/cert.pem"
# 3DES/SHA1 so that macOS `security` can read the bundle.
/usr/bin/openssl pkcs12 -export -name "hippo Developer ID" \
  -inkey "$work/key.pem" -in "$work/cert.pem" -out "$work/id.p12" \
  -keypbe PBE-SHA1-3DES -certpbe PBE-SHA1-3DES -macalg sha1 -passout "pass:$p12_pass"
# Apple's Developer ID intermediate, so the chain to Apple's root is complete.
curl -fsSL https://www.apple.com/certificateauthority/DeveloperIDG2CA.cer -o "$work/DeveloperIDG2CA.cer"

security create-keychain -p "$kc_pass" "$kc"
security set-keychain-settings -lut 3600 "$kc"
security unlock-keychain -p "$kc_pass" "$kc"
security import "$work/DeveloperIDG2CA.cer" -k "$kc"
security import "$work/id.p12" -k "$kc" -P "$p12_pass" -T /usr/bin/codesign
security set-key-partition-list -S apple-tool:,apple: -s -k "$kc_pass" "$kc" > /dev/null
security list-keychains -d user -s "$kc" $(security list-keychains -d user | tr -d '"')

identity="$(security find-identity -v -p codesigning "$kc" | awk -F'"' '/Developer ID Application/ {print $2; exit}')"
if [ -z "$identity" ]; then
  echo "No Developer ID Application identity found in the keychain." >&2
  security find-identity -v "$kc" >&2
  exit 1
fi
codesign --force --options runtime --timestamp --sign "$identity" --identifier ai.thalius.hippo "$bin"
codesign --verify --strict --verbose=2 "$bin"
echo "Signed as: $identity"

if [ -z "${APPLE_ID:-}" ] || [ -z "${APPLE_APP_PASSWORD:-}" ]; then
  echo "APPLE_APP_PASSWORD not set: signed but not notarized."
  exit 0
fi
ditto -c -k "$bin" "$work/hippo-notarize.zip"
xcrun notarytool submit "$work/hippo-notarize.zip" \
  --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" --password "$APPLE_APP_PASSWORD" --wait
echo "Notarized."
