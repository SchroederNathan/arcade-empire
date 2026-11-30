#!/bin/bash
# Archives the game after .ci/prepare-ios.sh:
#   bash .ci/build-ios.sh store <credentials.json>   # .exact/eas/app.ipa, signed for App Store Connect
#   bash .ci/build-ios.sh unsigned                   # .exact/eas/app.ipa, ad hoc signed, to check packaging
# The credentials file is EAS's eas.job.secrets.buildCredentials for one target.
# EXACT_BUILD_NUMBER is the build number. The version comes from release/app.json.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
OUT="$ROOT/.exact/eas"
mkdir -p "$OUT"
cd "$ROOT"

export EXACT_VERSION=${EXACT_VERSION:-$(node -p 'require("./release/app.json").expo.version')}
export EXACT_BUILD_NUMBER=${EXACT_BUILD_NUMBER:-1}
export EXACT_NON_EXEMPT_ENCRYPTION=false
echo "Version $EXACT_VERSION, build $EXACT_BUILD_NUMBER"

case "${1:-}" in
  store)
    [ -f "${2:-}" ] || { echo "usage: $0 store <credentials.json>" >&2; exit 2; }
    # shellcheck source=sign-ios.sh
    . "$ROOT/.ci/sign-ios.sh" "$2"
    bun exact.mjs ios --device --archive "$OUT/app.ipa" --json > "$OUT/artifact.json"
    ;;
  unsigned)
    bun exact.mjs ios --device --archive "$OUT/app.ipa" --unsigned --json > "$OUT/artifact.json"
    ;;
  *)
    echo "usage: $0 store <credentials.json> | unsigned" >&2
    exit 2
    ;;
esac
cat "$OUT/artifact.json"
