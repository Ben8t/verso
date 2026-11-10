#!/bin/zsh
set -euo pipefail
cd "${0:A:h}/.."
[[ -d dist/Verso.app ]] || { print -u2 "Build the app with scripts/bundle.sh first"; exit 1; }
stage="$(mktemp -d "$PWD/dist/.dmg.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
cp -cR dist/Verso.app "$stage/Verso.app"
ln -s /Applications "$stage/Applications"
cp packaging/Install.txt "$stage/Install.txt"
version="$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' dist/Verso.app/Contents/Info.plist)"
output="$PWD/dist/Verso-${version}-$(uname -m).dmg"
hdiutil create -volname Verso -srcfolder "$stage" -format UDZO -ov "$output"
hdiutil verify "$output"
(cd dist; shasum -a 256 "${output:t}" > "${output:t}.sha256")
print "Packaged $output"
