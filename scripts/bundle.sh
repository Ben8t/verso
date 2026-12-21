#!/bin/zsh
set -euo pipefail
cd "${0:A:h}/.."
mode="${1:-release}"
[[ "$mode" == release || "$mode" == debug ]] || { print -u2 "Usage: $0 [release|debug]"; exit 1; }
arch="$(uname -m)"
node_version=24.22.2
case "$arch" in
  arm64) node_arch=arm64; node_sha=aa9549349e47dffaa42dcf95d6e06ade8c4bdafc980979883b88767670df385a ;;
  x86_64) node_arch=x64; node_sha=d5e336d588c45be0c37dbd52cc29895593009ca4997a77a1fd02815131ed0e52 ;;
  *) print -u2 "Unsupported Mac architecture: $arch"; exit 1 ;;
esac
cache="$PWD/.verso/packaging-cache"
mkdir -p "$cache" "$PWD/dist"
archive="node-v${node_version}-darwin-${node_arch}.tar.gz"
if [[ ! -f "$cache/$archive" ]]; then
  curl --fail --location --retry 3 "https://nodejs.org/dist/v${node_version}/$archive" -o "$cache/$archive.part"
  mv "$cache/$archive.part" "$cache/$archive"
fi
print "$node_sha  $cache/$archive" | shasum -a 256 --check
if [[ "$mode" == release ]]; then
  CARGO_INCREMENTAL=0 cargo build --release --locked -j "${CARGO_BUILD_JOBS:-4}"
else
  cargo build --locked
fi

# Fresh staging prevents removed files and development dependencies leaking in.
stage="$(mktemp -d "$PWD/dist/.package.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
bundle="$stage/Verso.app"
resources="$bundle/Contents/Resources"
mkdir -p "$bundle/Contents/MacOS" "$resources/agent" "$resources/runtime/bin"
cp -c "target/$mode/verso" "$bundle/Contents/MacOS/verso"
cp agent/main.ts agent/runtime.ts agent/margin.ts "$resources/agent/"
mkdir -p "$resources/agent/mcp"
cp agent/mcp/config.ts agent/mcp/keychain.ts agent/mcp/manager.ts agent/mcp/oauth.ts "$resources/agent/mcp/"
cp package.json package-lock.json "$resources/"
npm ci --prefix "$resources" --omit=dev --ignore-scripts --no-audit --no-fund --cache "$cache/npm"
tar -xzf "$cache/$archive" -C "$stage"
node_root="$stage/node-v${node_version}-darwin-${node_arch}"
cp "$node_root/bin/node" "$resources/runtime/bin/node"
cp "$node_root/LICENSE" "$resources/runtime/LICENSE"
print "$node_version" > "$resources/runtime/VERSION"
cp packaging/Info.plist "$bundle/Contents/Info.plist"
cp assets/fonts/LICENSE.txt "$resources/Geist-LICENSE.txt"
cp assets/fonts/Newsreader-LICENSE.txt "$resources/Newsreader-LICENSE.txt"
swift -module-cache-path "$cache/swift" scripts/icon.swift assets/app-icon.png "$cache/Verso.iconset"
iconutil -c icns "$cache/Verso.iconset" -o "$resources/Verso.icns"
plutil -lint "$bundle/Contents/Info.plist"

identity="${VERSO_SIGN_IDENTITY:--}"
codesign --force --sign "$identity" "$resources/runtime/bin/node"
codesign --force --sign "$identity" "$bundle"
codesign --verify --deep --strict "$bundle"
rm -rf "$PWD/dist/Verso.app"
mv "$bundle" "$PWD/dist/Verso.app"
print "Built self-contained $mode app: $PWD/dist/Verso.app ($arch)"
