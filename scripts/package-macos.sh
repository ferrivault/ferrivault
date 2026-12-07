#!/usr/bin/env bash
# ==============================================================================
# Package FerriVault macOS release artifacts:
#   - Standalone binary (ferrivault-macos-<arch>)
#   - App Bundle DMG    (ferrivault-<version>-macos-<arch>.dmg) with FerriVault.app & icon.icns
#
# Usage:
#   ./scripts/package-macos.sh <binary_path> <version> <arch_label> <output_dir>
# ==============================================================================
set -euo pipefail

BINARY_PATH="${1:?Usage: $0 <binary_path> <version> <arch_label> <output_dir>}"
RAW_VERSION="${2:?Usage: $0 <binary_path> <version> <arch_label> <output_dir>}"
ARCH_LABEL="${3:?Usage: $0 <binary_path> <version> <arch_label> <output_dir>}"
OUT_DIR="${4:?Usage: $0 <binary_path> <version> <arch_label> <output_dir>}"

VERSION="${RAW_VERSION#v}"

if [[ ! -f "$BINARY_PATH" ]]; then
  echo "Error: binary not found at $BINARY_PATH" >&2
  exit 1
fi

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ICON_ICNS="$REPO_ROOT/assets/icons/icon.icns"

mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"

WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

echo "==> Copying standalone macOS binary"
cp "$BINARY_PATH" "$OUT_DIR/ferrivault-macos-${ARCH_LABEL}"
chmod 0755 "$OUT_DIR/ferrivault-macos-${ARCH_LABEL}"

echo "==> Assembling FerriVault.app bundle with icon.icns"
DMG_STAGE="$WORK_DIR/dmg-stage"
APP_BUNDLE="$DMG_STAGE/FerriVault.app"
mkdir -p "$APP_BUNDLE/Contents/MacOS" "$APP_BUNDLE/Contents/Resources"

cp "$BINARY_PATH" "$APP_BUNDLE/Contents/MacOS/ferrivault"
chmod 0755 "$APP_BUNDLE/Contents/MacOS/ferrivault"
cp "$ICON_ICNS" "$APP_BUNDLE/Contents/Resources/icon.icns"

cat > "$APP_BUNDLE/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleDisplayName</key>
  <string>FerriVault</string>
  <key>CFBundleExecutable</key>
  <string>ferrivault</string>
  <key>CFBundleIconFile</key>
  <string>icon.icns</string>
  <key>CFBundleIdentifier</key>
  <string>io.ferrivault.app</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>FerriVault</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key>
  <string>11.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
EOF

ln -s /Applications "$DMG_STAGE/Applications"

echo "==> Creating DMG image"
hdiutil create \
  -volname "FerriVault ${VERSION}" \
  -srcfolder "$DMG_STAGE" \
  -ov \
  -format UDZO \
  "$OUT_DIR/ferrivault-${VERSION}-macos-${ARCH_LABEL}.dmg"

echo "==> Generated macOS release artifacts in $OUT_DIR:"
ls -lh "$OUT_DIR"
