#!/usr/bin/env bash
# Install the package, open a note with it in a virtual screen, hand it a second one, and remove it.
# Then start the AppImage. For the build workflow: it changes the system it runs on.
set -euo pipefail
deb="$(realpath "$1")" image="$(realpath "$2")"
work="$(mktemp -d)"
export XDG_CONFIG_HOME="$work/config" HOME="$work"
mkdir -p "$work/notes" shots
printf '# From the desktop\n\nOpened by its path.\n' > "$work/notes/one note.md"
printf '# The second\n\nHanded over.\n' > "$work/notes/two.md"
sudo apt-get install -y -qq "$deb"
desktop-file-validate /usr/share/applications/xyz.srlgpta.hush.desktop
grep -q '^MimeType=.*text/markdown' /usr/share/applications/xyz.srlgpta.hush.desktop
test -f /usr/share/icons/hicolor/256x256/apps/xyz.srlgpta.hush.png
cat > "$work/session.sh" <<'IN'
set -eu
openbox & sleep 1
title() { xdotool search --onlyvisible --name '' getwindowname %@ 2>/dev/null | grep -i hush | head -1; }
# Its window is translucent, which a picture of the whole screen leaves out.
shot() { import -window "$(xdotool search --onlyvisible --name Hush | tail -1)" "shots/$1.png"; }
hush "$1/notes/one note.md" & app=$!
for _ in $(seq 40); do sleep 0.5; [ -n "$(title)" ] && break; done
sleep 4
kill -0 $app || { echo "Hush stopped by itself"; exit 1; }
shot one
# What the desktop does for a file: a second launch with its address, which hands it over and ends.
timeout 10 hush "file://$1/notes/two.md"
sleep 2
shot two
[ "$(pgrep -xc hush)" = 1 ] || { echo "two of them are running"; exit 1; }
# Opened for a file, it asks nothing and saves nothing until a setting is changed: here, the zoom.
xdotool key ctrl+equal; sleep 2
[ -s "$XDG_CONFIG_HOME/hush/preferences.json" ] || { echo "no preferences"; find "$1"; exit 1; }
shot large
xdotool key ctrl+q; sleep 3
if kill -0 $app 2>/dev/null; then echo "Ctrl Q did nothing"; exit 1; fi
chmod +x "$2"
APPIMAGE_EXTRACT_AND_RUN=1 "$2" & app=$!
sleep 8
kill -0 $app || { echo "The AppImage stopped by itself"; exit 1; }
shot image
xdotool key ctrl+q; sleep 2
IN
dbus-run-session -- xvfb-run -a -s '-screen 0 1280x860x24' bash "$work/session.sh" "$work" "$image"
colours="$(identify -format '%k' shots/one.png)"
echo "The first picture has $colours colours"
[ "$colours" -gt 200 ] || { echo "that is an empty screen"; exit 1; }
if compare -metric AE shots/one.png shots/two.png null: 2>/dev/null; then echo "the second note didn't open"; exit 1; fi
sudo apt-get remove -y -qq hush
if command -v hush; then echo "it is still there"; exit 1; fi
echo "All well"
