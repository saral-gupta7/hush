#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
DIST_DIR="$ROOT_DIR/dist"
NAME="Hush"
ID="xyz.srlgpta.hush"
VERSION="2.10.0"
# A preview installs beside the released app, with its own name and preferences.
if [[ "${1:-}" == "--preview" ]]; then
  NAME="Hush Preview"
  ID="xyz.srlgpta.hush.preview"
  VERSION="2.10.0"
  export HUSH_PREVIEW=1
else
  unset HUSH_PREVIEW
fi
APP_BUNDLE="$DIST_DIR/$NAME.app"
CONTENTS="$APP_BUNDLE/Contents"
MACOS_DIR="$CONTENTS/MacOS"
RESOURCES_DIR="$CONTENTS/Resources"
cd "$ROOT_DIR"
TARGET_DIR="${CARGO_TARGET_DIR:-target}"
# Build a universal binary when the Intel target is installed, otherwise the local arch.
if rustup target list --installed 2>/dev/null | grep -q x86_64-apple-darwin; then
  for arch in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build --release --locked --bin hush --target "$arch"
  done
  BIN_PATH="$TARGET_DIR/hush-universal"
  lipo -create -output "$BIN_PATH" \
    "$TARGET_DIR/aarch64-apple-darwin/release/hush" \
    "$TARGET_DIR/x86_64-apple-darwin/release/hush"
else
  cargo build --release --locked --bin hush
  BIN_PATH="$TARGET_DIR/release/hush"
fi
test -x "$BIN_PATH"

rm -rf "$APP_BUNDLE"
mkdir -p "$MACOS_DIR" "$RESOURCES_DIR"
install -m 755 "$BIN_PATH" "$MACOS_DIR/Hush"
cp Scripts/Hush.icns "$RESOURCES_DIR/Hush.icns"
cp LICENSE "$RESOURCES_DIR/LICENSE.txt"
cp Scripts/Rune-LICENSE.txt "$RESOURCES_DIR/Rune-LICENSE.txt"

cat > "$CONTENTS/Info.plist" << EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>$NAME</string>
    <key>CFBundleExecutable</key>
    <string>Hush</string>
    <key>CFBundleIconFile</key>
    <string>Hush</string>
    <key>CFBundleIdentifier</key>
    <string>$ID</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>$NAME</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$VERSION</string>
    <key>CFBundleVersion</key>
    <string>22</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.productivity</string>
    <key>LSMinimumSystemVersion</key>
    <string>15.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key>
            <string>Markdown Document</string>
            <key>CFBundleTypeExtensions</key>
            <array>
                <string>md</string>
                <string>markdown</string>
            </array>
            <key>CFBundleTypeRole</key>
            <string>Editor</string>
        </dict>
    </array>
</dict>
</plist>
EOF

echo "==> Signing $NAME.app (ad-hoc local signature)..."
codesign --force --sign - "$APP_BUNDLE"
codesign --verify --strict "$APP_BUNDLE"

echo "==> Done! App bundle ready at: $APP_BUNDLE"
ls -lh "$MACOS_DIR/Hush"
lipo -archs "$MACOS_DIR/Hush"

if [[ "${1:-}" == "--dmg" ]]; then
  # A drag-to-install disk image: Hush.app beside a link to /Applications.
  STAGE="$(mktemp -d)"
  trap 'rm -rf "$STAGE"' EXIT
  ditto "$APP_BUNDLE" "$STAGE/Hush.app"
  ln -s /Applications "$STAGE/Applications"
  rm -f "$DIST_DIR/Hush.dmg"
  hdiutil create -quiet -volname "Hush" -srcfolder "$STAGE" -fs HFS+ -format ULMO -ov "$DIST_DIR/Hush.dmg"
  hdiutil verify -quiet "$DIST_DIR/Hush.dmg"
  # The hash that the site, the release and Homebrew check it against.
  SUM="$(cd "$DIST_DIR" && shasum -a 256 Hush.dmg)"
  echo "$SUM" > web/Hush.dmg.sha256
  sed -i '' -e "s/^  version \".*/  version \"$VERSION\"/" -e "s/^  sha256 \".*/  sha256 \"${SUM%% *}\"/" Casks/hush.rb
  echo "==> Disk image: $DIST_DIR/Hush.dmg ($(du -h "$DIST_DIR/Hush.dmg" | cut -f1))"
fi
