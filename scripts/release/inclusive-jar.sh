#!/usr/bin/env bash
# Builds Soulshale Inclusive server launcher jars (linux-x86_64 and linux-aarch64)
# for free and paid Minecraft hosts that only run `java -jar <file>.jar nogui`
# (TickHosting, FalixNodes, Minefort, Pterodactyl, etc.).
#
# Reuses tools/jar-launcher (Java 8 bytecode) and the pinned XZ for Java decoder
# from scripts/release/server-jar.sh, keeping upstream server-jar.sh unmodified.
#
# Usage:
#   scripts/release/inclusive-jar.sh <bin-dir> <licenses-dir> <out-dir>
#
# Expects:
#   <bin-dir>/<stem>-linux-x86_64
#   <bin-dir>/<stem>-linux-aarch64
#   <licenses-dir>/linux-x86_64/THIRD-PARTY-LICENSES
#   <licenses-dir>/linux-aarch64/THIRD-PARTY-LICENSES
#
# Writes:
#   <out-dir>/<stem>-linux-x86_64.jar
#   <out-dir>/<stem>-linux-aarch64.jar
#   <out-dir>/soulshale-inclusive-linux-x86_64.jar  (stable latest-release filename)
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
bin_dir="$(cd "$1" && pwd)"
licenses_dir="$(cd "$2" && pwd)"
mkdir -p "$3"
out_dir="$(cd "$3" && pwd)"

version="${SOULSHALE_VERSION:-$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n 1)}"
mc="${SOULSHALE_MC:-}"
if [[ -z "$mc" ]]; then
  for p in "$root"/data/*/version.toml; do
    [[ -f "$p" ]] || continue
    mc="$(sed -n 's/^id = "\(.*\)"$/\1/p' "$p" | head -n 1)"
    [[ -n "$mc" ]] && break
  done
fi
[[ -n "$version" && -n "$mc" ]] || { echo "could not determine version or minecraft id" >&2; exit 1; }
stem="${SOULSHALE_STEM:-soulshale-${version}-mc${mc}}"

platforms=(linux-x86_64 linux-aarch64)
xz_jar="org/tukaani/xz/1.12/xz-1.12.jar"
xz_sha256="3e158a87bd73d8afb4b6e8239c013b7d049c48563f45860ce99cd2e448cf4a6b"
mirrors=(https://repo1.maven.org/maven2 https://maven-central.storage-download.googleapis.com/maven2)

for platform in "${platforms[@]}"; do
  [[ -f "$bin_dir/$stem-$platform" ]] || { echo "missing binary: $bin_dir/$stem-$platform" >&2; exit 1; }
  [[ -f "$licenses_dir/$platform/THIRD-PARTY-LICENSES" ]] || { echo "missing licenses: $licenses_dir/$platform/THIRD-PARTY-LICENSES" >&2; exit 1; }
done

jdk="${JAVA_HOME:+$JAVA_HOME/bin/}"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
classes="$stage/classes" common="$stage/common" packed="$stage/packed"
mkdir -p "$classes" "$common/soulshale" "$packed/soulshale" "$stage/lines"

for mirror in "${mirrors[@]}"; do
  curl -fsSL --retry 6 --retry-all-errors --retry-delay 10 -o "$stage/xz.jar" "$mirror/$xz_jar" && break
done
echo "$xz_sha256  $stage/xz.jar" | sha256sum -c --quiet - \
  || { echo "XZ for Java SHA-256 mismatch" >&2; exit 1; }

unzip -q "$stage/xz.jar" 'org/tukaani/xz/*' -d "$classes"
# shellcheck disable=SC2046 # launcher source paths contain no spaces
"${jdk}javac" --release 8 -encoding UTF-8 -Xlint:all,-options -Werror -cp "$stage/xz.jar" \
  -d "$classes" $(find "$root/tools/jar-launcher/src" -name '*.java')

for platform in "${platforms[@]}"; do
  file="$bin_dir/$stem-$platform"
  mkdir -p "$packed/soulshale/$platform"
  sha="$(sha256sum "$file" | cut -d' ' -f1)"
  size="$(stat -c %s "$file")"
  echo "$platform $sha $size soulshale" >"$stage/lines/$platform"
  cp "$licenses_dir/$platform/THIRD-PARTY-LICENSES" "$packed/soulshale/$platform/THIRD-PARTY-LICENSES"
  xz -T1 -9e --check=crc32 -c "$file" >"$packed/soulshale/$platform/programs.xz"
done

cp "$root/crates/soulshale-plugin-bridge/openbukkit.txt" "$common/soulshale/"
grep -qE '^java [0-9]+$' "$common/soulshale/openbukkit.txt" \
  || { echo "openbukkit.txt missing java <release> line" >&2; exit 1; }
cp "$root/LICENSE" "$root/NOTICE" "$common/"
{
  echo "Third-party software in the starter of this jar. The Soulshale program inside carries its"
  echo "own: soulshale/<platform>/THIRD-PARTY-LICENSES."
  echo
  cat "$root/scripts/release/licenses/xz-java.txt"
} >"$common/THIRD-PARTY-LICENSES"

date="$(git -C "$root" log -1 --format=%cI)"

for platform in "${platforms[@]}"; do
  out="$out_dir/$stem-$platform.jar"
  files="$stage/files-$platform"
  mkdir -p "$files"
  cp -r "$common/." "$files/"
  {
    echo "# Soulshale Inclusive launcher jar (scripts/release/inclusive-jar.sh)."
    echo "release $version-mc$mc"
    echo "platforms ${platforms[*]}"
    cat "$stage/lines/$platform"
  } >"$files/soulshale/release.txt"
  mkdir -p "$files/soulshale/$platform"
  cp "$packed/soulshale/$platform/THIRD-PARTY-LICENSES" "$files/soulshale/$platform/"
  "${jdk}jar" --create --file "$out" --main-class dev.soulshale.launcher.Launcher \
    --date "$date" -C "$classes" . -C "$files" .
  "${jdk}jar" --update --no-compress --file "$out" --date "$date" \
    -C "$packed" "soulshale/$platform/programs.xz"
  unzip -tq "$out" >/dev/null
done

cp "$out_dir/$stem-linux-x86_64.jar" "$out_dir/soulshale-inclusive-linux-x86_64.jar"

if [[ "$(uname -s)-$(uname -m)" == Linux-x86_64 ]]; then
  smoke="$stage/smoke"
  mkdir -p "$smoke"
  said="$(cd "$smoke" && "${jdk}java" -jar "$out_dir/$stem-linux-x86_64.jar" version nogui)"
  grep -q "^Soulshale $version " <<<"$said" || { echo "unexpected jar output: $said" >&2; exit 1; }
  echo "smoke test $stem-linux-x86_64.jar: $said"

  wrong="$(cd "$smoke" && "${jdk}java" -jar "$out_dir/$stem-linux-aarch64.jar" version 2>&1)" && exit 1
  grep -qF "$stem-linux-x86_64.jar" <<<"$wrong" || { echo "unexpected arch mismatch output: $wrong" >&2; exit 1; }
fi

ls -lh "$out_dir"/*.jar
