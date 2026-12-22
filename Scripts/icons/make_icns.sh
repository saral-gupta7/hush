#!/bin/sh
# Build Scripts/Hush.icns from one of the icon designs: meter (default), dusk, enso, or cursor.
set -eu
cd "$(dirname "$0")"
name="${1:-meter}"
set_dir="$(mktemp -d)/Hush.iconset"
mkdir -p "$set_dir"
for size in 16 32 128 256 512; do
  rsvg-convert -w "$size" -h "$size" "$name.svg" -o "$set_dir/icon_${size}x${size}.png"
  rsvg-convert -w $((size * 2)) -h $((size * 2)) "$name.svg" -o "$set_dir/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$set_dir" -o ../Hush.icns
echo "==> Scripts/Hush.icns from $name.svg"
