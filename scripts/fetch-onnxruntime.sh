#!/usr/bin/env bash
# Download the pinned ONNX Runtime library that `--features bundled-onnx` puts in the binary.
#   scripts/fetch-onnxruntime.sh <target triple> <out.so>
set -euo pipefail
target="${1:?target triple, e.g. x86_64-unknown-linux-gnu}"
out="${2:?output .so}"
root="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=/dev/null
. "$root/deploy/onnxruntime.env"
var="SHA256_${target//-/_}"
expected="${!var:-}"
[ -n "$expected" ] || { echo "no pinned checksum for $target" >&2; exit 1; }
case "$target" in
  x86_64-*) arch=x64 ;;
  aarch64-*) arch=aarch64 ;;
esac

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
name="onnxruntime-linux-$arch-$ONNXRUNTIME_VERSION"
url="https://github.com/microsoft/onnxruntime/releases/download/v$ONNXRUNTIME_VERSION/$name.tgz"
echo "downloading $url"
curl -fsSL --retry 3 "$url" -o "$work/ort.tgz"
actual="$( (sha256sum "$work/ort.tgz" 2>/dev/null || shasum -a 256 "$work/ort.tgz") | awk '{print $1}')"
[ "$actual" = "$expected" ] || { echo "checksum mismatch: $actual != $expected" >&2; exit 1; }
tar -C "$work" -xzf "$work/ort.tgz"
mkdir -p "$(dirname "$out")"
cp -L "$work/$name/lib/libonnxruntime.so" "$out"
echo "wrote $out ($(du -h "$out" | cut -f1))"
