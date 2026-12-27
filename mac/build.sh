#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=target/release/stargate
out=target/mac-app
sources=(mac/main.swift)
case ${1:-app} in
  app) ;;
  fixture|real)
    out=target/mac-test-$1
    sources+=(-D HARNESS mac/Harness.swift)
    if [[ $1 == fixture ]]; then
      mkdir -p "$out"
      cli=$out/test-cli
      swiftc mac/Fixture.swift -o "$cli"
    fi ;;
  *) exit 2 ;;
esac
[[ -x $cli ]] || { printf 'Missing %s; build the release CLI first.\n' "$cli" >&2; exit 1; }
app=$out/STARGATE.app
mkdir -p "$app/Contents/"{MacOS,Resources}
swiftc -swift-version 6 -warnings-as-errors -O "${sources[@]}" -framework AppKit -o "$app/Contents/MacOS/STARGATE"
install -m 755 "$cli" "$app/Contents/Resources/stargate"
cp mac/Info.plist "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
printf '%s\n' "$app"
