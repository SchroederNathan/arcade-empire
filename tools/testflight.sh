#!/bin/bash
# Sends the game to TestFlight with EAS.
#   tools/testflight.sh            # EAS builds and signs the .ipa, then EAS Submit uploads it
#   tools/testflight.sh --check    # says what is still missing, and starts no build
# EAS increments the build number. The version comes from release/app.json.
# The first run needs the one-time setup in README.md, "Send a build to TestFlight".
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
RELEASE="$ROOT/release"
cd "$RELEASE"

missing=0
note() { echo "testflight: $1" >&2; missing=1; }

command -v eas >/dev/null || note "no eas command. Install it with npm install -g eas-cli."
[ -d node_modules ] || note "no release/node_modules. Run bun install in release/."
node -e 'process.exit(require("./eas.json").submit?.production?.ios?.ascAppId ? 0 : 1)' \
  || note "release/eas.json has no submit.production.ios.ascAppId. Create the app in App Store Connect and add its Apple ID."
if [ -n "$(git -C "$ROOT" status --porcelain)" ]; then
  note "the working tree has changes that are not committed. Commit them, so the build matches a commit."
fi

if [ "$missing" = 1 ]; then exit 1; fi
if [ "${1:-}" = --check ]; then
  echo "testflight: ready. $(node -p '`${require("./app.json").expo.name} ${require("./app.json").expo.version}`')"
  exit 0
fi

exec eas build --platform ios --profile production --auto-submit --non-interactive
