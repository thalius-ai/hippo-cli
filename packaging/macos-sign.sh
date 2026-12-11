#!/usr/bin/env bash
# macos-sign.sh BINARY
# Signs with the Developer ID certificate and notarizes. Skips (exit 0) until the
# Apple secrets exist, so unsigned test releases still build.
set -euo pipefail
bin="$1"
if [ -z "${APPLE_CERT_P12:-}" ] || [ -z "${APPLE_TEAM_ID:-}" ]; then
  echo "Apple signing secrets not set: the macOS binary stays unsigned."
  exit 0
fi
kc="$RUNNER_TEMP/sign.keychain-db"
kc_pass="$(openssl rand -hex 24)"
echo "$APPLE_CERT_P12" | base64 --decode > "$RUNNER_TEMP/cert.p12"
security create-keychain -p "$kc_pass" "$kc"
security set-keychain-settings -lut 3600 "$kc"
security unlock-keychain -p "$kc_pass" "$kc"
security import "$RUNNER_TEMP/cert.p12" -k "$kc" -P "$APPLE_CERT_PASSWORD" -T /usr/bin/codesign
security set-key-partition-list -S apple-tool:,apple: -s -k "$kc_pass" "$kc" > /dev/null
security list-keychains -d user -s "$kc"
rm -f "$RUNNER_TEMP/cert.p12"

identity="$(security find-identity -v -p codesigning "$kc" | awk -F'"' '/Developer ID Application/ {print $2; exit}')"
codesign --force --options runtime --timestamp --sign "$identity" --identifier ai.thalius.hippo "$bin"
codesign --verify --strict --verbose=2 "$bin"

zip -j "$RUNNER_TEMP/hippo-notarize.zip" "$bin"
xcrun notarytool submit "$RUNNER_TEMP/hippo-notarize.zip" \
  --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" --password "$APPLE_APP_PASSWORD" --wait
security delete-keychain "$kc"
echo "Signed and notarized."
