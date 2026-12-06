#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root"

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) platform=linux-x64 ;;
  Linux-aarch64) platform=linux-arm64 ;;
  Darwin-arm64) platform=macos-arm64 ;;
  Darwin-x86_64) platform=macos-x64 ;;
  *) printf 'Unsupported package platform: %s %s\n' "$(uname -s)" "$(uname -m)" >&2; exit 1 ;;
esac

metadata=$(cargo metadata --locked --no-deps --format-version 1)
version=$(node -e 'const fs=require("node:fs");const p=JSON.parse(fs.readFileSync(0,"utf8")).packages.find(p=>p.name==="sighashlab");process.stdout.write(p.version)' <<< "$metadata")
target=$(node -e 'const fs=require("node:fs");process.stdout.write(JSON.parse(fs.readFileSync(0,"utf8")).target_directory)' <<< "$metadata")

npm --prefix web ci
npm --prefix web run build
cargo build --release --locked

name="SighashLab-v${version}-${platform}"
output="$root/target/packages"
mkdir -p "$output"
stage=$(mktemp -d "$output/stage-XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
bundle="$stage/$name"
mkdir -p "$bundle/web"
cp "$target/release/sighashlab" "$bundle/"
cp -R web/dist "$bundle/web/dist"
cp LICENSE.txt "$bundle/"
printf 'SighashLab %s\n\nExtract the archive and run ./start-sighashlab.\nOpen http://127.0.0.1:4173 and keep the terminal open.\nPress Ctrl+C to stop the server.\n' "$version" > "$bundle/START-HERE.txt"
cp scripts/start-sighashlab "$bundle/start-sighashlab"
chmod +x "$bundle/start-sighashlab"

archive="$name.tar.gz"
tar -C "$stage" -czf "$output/$archive" "$name"
(
  cd "$output"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$archive" > "$archive.sha256"
  else
    shasum -a 256 "$archive" > "$archive.sha256"
  fi
)
printf '%s\n' "$output/$archive"
