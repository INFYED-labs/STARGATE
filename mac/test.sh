#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
mode=${1:-fixture}
case $mode in
  fixture) ;;
  real) [[ $# == 2 && $2 =~ ^[0-9]+$ ]] || { printf 'Usage: bash mac/test.sh real PORT\n' >&2; exit 2; } ;;
  *) exit 2 ;;
esac
bash mac/build.sh "$mode"
cd "target/mac-test-$mode"
exec STARGATE.app/Contents/MacOS/STARGATE "$mode" "${2:-19234}"
