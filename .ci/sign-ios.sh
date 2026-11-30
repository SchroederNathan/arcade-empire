# Sourced by .ci/build-ios.sh with the path of EAS's build credentials (JSON).
# Imports the target's certificate into a temporary keychain and exports
# EXACT_IDENTITY and EXACT_PROFILE for `bun exact.mjs ios --device --archive`.
# Use only on an ephemeral worker. Do not turn on shell tracing around credentials.
# Adapted from "Import an iOS signing identity on a CI worker" in Exact's docs/reference.md.
set -eu
set +x

CI_SIGN_DIR=$(mktemp -d)
CI_KEYCHAIN="$CI_SIGN_DIR/build.keychain-db"
CI_KEYCHAIN_PASSWORD=$(openssl rand -hex 24)
trap 'security delete-keychain "$CI_KEYCHAIN" 2>/dev/null || true; rm -rf "$CI_SIGN_DIR"' EXIT

# One target holds the certificate, its password and the provisioning profile.
node - "$1" "$CI_SIGN_DIR" <<'CREDENTIALS'
const fs = require('fs');
const [file, dir] = process.argv.slice(2);
const targets = Object.values(JSON.parse(fs.readFileSync(file, 'utf8')) ?? {});
if (targets.length !== 1) throw new Error(`expected credentials for 1 target, got ${targets.length}`);
const [{ provisioningProfileBase64, distributionCertificate }] = targets;
fs.writeFileSync(`${dir}/cert.p12`, Buffer.from(distributionCertificate.dataBase64, 'base64'));
fs.writeFileSync(`${dir}/cert.password`, distributionCertificate.password);
fs.writeFileSync(`${dir}/profile.mobileprovision`, Buffer.from(provisioningProfileBase64, 'base64'));
CREDENTIALS

security create-keychain -p "$CI_KEYCHAIN_PASSWORD" "$CI_KEYCHAIN"
security set-keychain-settings -lut 21600 "$CI_KEYCHAIN"
security unlock-keychain -p "$CI_KEYCHAIN_PASSWORD" "$CI_KEYCHAIN"
security import "$CI_SIGN_DIR/cert.p12" -k "$CI_KEYCHAIN" -P "$(cat "$CI_SIGN_DIR/cert.password")" -T /usr/bin/codesign >/dev/null
security set-key-partition-list -S apple-tool:,apple: -s -k "$CI_KEYCHAIN_PASSWORD" "$CI_KEYCHAIN" >/dev/null
security list-keychains -d user -s "$CI_KEYCHAIN"
EXACT_IDENTITY=$(security find-identity -v -p codesigning "$CI_KEYCHAIN" | awk '/[0-9A-F]{40}/ {print $2}')
test "$(printf '%s\n' "$EXACT_IDENTITY" | wc -l | tr -d ' ')" = 1
test -n "$EXACT_IDENTITY"
EXACT_PROFILE="$CI_SIGN_DIR/profile.mobileprovision"
export EXACT_IDENTITY EXACT_PROFILE
