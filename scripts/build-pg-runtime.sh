#!/usr/bin/env bash
# Build the Postgres + pgvector runtime archive that `--features embedded-db` puts in the binary.
#   scripts/build-pg-runtime.sh <target triple> <out.tar.gz>
# Downloads the pinned Postgres release, checks its SHA-256 (and its provenance when `gh` is
# logged in, as in CI), compiles pgvector against it, and packs a trimmed bin/ lib/ share/.
set -euo pipefail
target="${1:?target triple, e.g. x86_64-unknown-linux-gnu}"
out="${2:?output .tar.gz}"
root="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=/dev/null
. "$root/deploy/postgres-runtime.env"
var="SHA256_${target//-/_}"
expected="${!var:-}"
[ -n "$expected" ] || { echo "no pinned checksum for $target" >&2; exit 1; }

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
name="postgresql-$PG_VERSION-$target"
url="https://github.com/theseus-rs/postgresql-binaries/releases/download/$PG_VERSION/$name.tar.gz"
echo "downloading $url"
curl -fsSL "$url" -o "$work/pg.tar.gz"
actual="$( (sha256sum "$work/pg.tar.gz" 2>/dev/null || shasum -a 256 "$work/pg.tar.gz") | awk '{print $1}')"
[ "$actual" = "$expected" ] || { echo "checksum mismatch: $actual != $expected" >&2; exit 1; }
if [ -n "${GH_TOKEN:-}" ] && command -v gh >/dev/null; then
  gh attestation verify "$work/pg.tar.gz" --repo theseus-rs/postgresql-binaries
fi
mkdir "$work/x"
tar -C "$work/x" -xzf "$work/pg.tar.gz"
pg="$work/x/$name"

echo "building pgvector $PGVECTOR_VERSION"
git -c advice.detachedHead=false clone -q --depth 1 --branch "$PGVECTOR_VERSION" https://github.com/pgvector/pgvector.git "$work/pgvector"
# Portable code: no -march=native in a binary that runs on other machines. No JIT bitcode
# (with_llvm=no): it needs the clang Postgres was built with, and only serves the optional JIT.
# On macOS, pg_config carries the SDK path of the machine that built Postgres: use this one's.
sysroot=()
if [ "$(uname)" = Darwin ]; then sysroot=(PG_SYSROOT="$(xcrun --show-sdk-path)"); fi
make -s -C "$work/pgvector" PG_CONFIG="$pg/bin/pg_config" OPTFLAGS="" with_llvm=no "${sysroot[@]}"
ext=so; [ -f "$work/pgvector/vector.dylib" ] && ext=dylib
cp "$work/pgvector/vector.$ext" "$pg/lib/"
cp "$work/pgvector/vector.control" "$pg/share/extension/"
cp "$work/pgvector"/sql/vector--*.sql "$pg/share/extension/"

echo "packing"
rt="$work/runtime"
mkdir -p "$rt/bin"
for b in postgres initdb pg_ctl pg_dump pg_restore psql pg_upgrade pg_controldata pg_isready; do
  cp "$pg/bin/$b" "$rt/bin/"
done
cp -R "$pg/lib" "$rt/lib"
rm -rf "$rt/lib/bitcode" "$rt/lib/pkgconfig" "$rt/lib/"*.a
# PL/Python is not used: it would bring a whole Python and its libraries.
rm -rf "$rt/lib/"*plpython* "$rt/lib/"libpython* "$rt/lib/"python3* "$rt/lib/pgxs"
if [ "$(uname)" = Linux ]; then
  # The release bundles its build machine's C++ libraries, which need a newer glibc than Postgres
  # does: take this machine's (ubuntu-22.04 in CI). Nothing uses the other two once Python is out.
  rm -f "$rt/lib/"libexpat.so* "$rt/lib/"libcrypt.so*
  for l in libstdc++.so.6 libgcc_s.so.1; do
    cp -L --remove-destination "$(g++ -print-file-name="$l")" "$rt/lib/$l"
  done
  # Homy runs on glibc 2.35 and newer (docs/self-hosting.md).
  max=2.35
  newer="$(find "$rt" -type f \( -path '*/bin/*' -o -name '*.so*' \) -print0 |
    while IFS= read -r -d '' f; do
      v="$(objdump -T "$f" 2>/dev/null | grep -o 'GLIBC_[0-9.]*' | cut -d_ -f2 | sort -V | tail -1 || true)"
      if [ -n "$v" ] && [ "$(printf '%s\n' "$v" "$max" | sort -V | tail -1)" != "$max" ]; then
        echo "${f#"$rt"/} needs glibc $v"
      fi
    done)"
  [ -z "$newer" ] || { echo "$newer" >&2; echo "newer than glibc $max" >&2; exit 1; }
fi
cp -R "$pg/share" "$rt/share"
rm -rf "$rt/share/doc" "$rt/share/man"
cp "$pg/LICENSE" "$rt/POSTGRES-LICENSE" 2>/dev/null || cp "$pg/COPYRIGHT" "$rt/POSTGRES-LICENSE"
cp "$work/pgvector/LICENSE" "$rt/PGVECTOR-LICENSE"
printf 'postgres %s\npgvector %s\ntarget %s\n' "$PG_VERSION" "$PGVECTOR_VERSION" "$target" > "$rt/VERSION"
mkdir -p "$(dirname "$out")"
tar -C "$rt" -czf "$out" .
echo "wrote $out ($(du -h "$out" | cut -f1))"
