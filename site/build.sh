#!/bin/sh
# Puts the site and the images it uses into the folder given ($1), which GitHub
# Pages serves next to the APT repository. The pages' {{version}} and {{year}}
# are filled in here.
set -eu
out="$1"
here="$(cd "$(dirname "$0")" && pwd)"
root="$here/.."
version="$(sed -n 's/^  "version": "\(.*\)",$/\1/p' "$root/package.json")"
year="$(date +%Y)"
mkdir -p "$out/img"
cp -R "$here/style.css" "$here/icons.svg" "$here/js" "$here/fonts" "$out/"
for page in index features download; do
  sed -e "s/{{version}}/$version/g" -e "s/{{year}}/$year/g" \
    "$here/$page.html" >"$out/$page.html"
done
cp "$root/static/app-icon.png" "$out/img/"
for shot in device-map device-map-dark chart library; do
  cp "$root/assets/screenshots/$shot.png" "$out/img/"
done
for shot in write-values simulator; do
  cp "$root/manual/screenshots/$shot.png" "$out/img/"
done
