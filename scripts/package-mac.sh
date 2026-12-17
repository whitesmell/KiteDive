#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=14.0
npm run build
cargo build --manifest-path src-tauri/Cargo.toml --locked --release
out="${KITEDIVE_OUTPUT:-release}"
app="$out/KiteDive.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp src-tauri/Info.plist "$app/Contents/"
cp src-tauri/icons/KiteDive.icns "$app/Contents/Resources/"
cp src-tauri/target/release/kitedive "$app/Contents/MacOS/KiteDive"
if [[ "$(uname -m)" == arm64 ]]; then bash scripts/bundle-speech.sh "$app"; fi
codesign --force --sign "${KITEDIVE_SIGN_ID:--}" "$app"
codesign --verify --strict --verbose "$app"
ditto -c -k --keepParent "$app" "$out/KiteDive-macOS-arm64.zip"
if [[ "${1:-}" == "--dmg" ]]; then
  hdiutil create -ov -volname KiteDive -srcfolder "$app" -format UDZO "$out/KiteDive-macOS-arm64.dmg"
  hdiutil verify "$out/KiteDive-macOS-arm64.dmg"
fi
