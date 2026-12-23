#!/bin/sh
# Build Scripts/Hush.icns from meter.svg. hush.png and hush.ico, for Linux and Windows, are the same tile
# without the margin a Mac icon has around it.
set -eu
cd "$(dirname "$0")"
set_dir="$(mktemp -d)/Hush.iconset"
mkdir -p "$set_dir"
for size in 16 32 128 256 512; do
  rsvg-convert -w "$size" -h "$size" meter.svg -o "$set_dir/icon_${size}x${size}.png"
  rsvg-convert -w $((size * 2)) -h $((size * 2)) meter.svg -o "$set_dir/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$set_dir" -o ../Hush.icns
echo "==> Scripts/Hush.icns from meter.svg"
