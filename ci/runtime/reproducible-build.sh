#!/usr/bin/env bash
# Build the runtime twice, from two copies of the tree at different paths
# with separate target directories, and require identical binaries.
#
#   ci/runtime/reproducible-build.sh WORKDIR
#
# Same toolchain, same lock file, paths remapped. What this proves: the build
# does not depend on where it happens or on leftover state. What it does not
# prove: that a different toolchain release gives the same bytes; the
# toolchain version is printed so a later run can be compared.
set -euo pipefail

work=${1:?work directory}
src=$(git rev-parse --show-toplevel)
mkdir -p "$work"
rustc --version --verbose
cargo --version

hashes=()
for side in a b; do
  tree="$work/tree-$side"
  rm -rf "$tree"
  mkdir -p "$tree"
  git -C "$src" archive HEAD | tar -x -C "$tree"
  (
    cd "$tree"
    export CARGO_TARGET_DIR="$work/target-$side"
    export CARGO_INCREMENTAL=0
    export SOURCE_DATE_EPOCH=0
    export RUSTFLAGS="--remap-path-prefix=$tree=/syndeo --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
    cargo build --locked --release -p syndeo-runtime --bin syndeo-runtime
  )
  hashes+=("$(sha256sum "$work/target-$side/release/syndeo-runtime" | cut -d' ' -f1)")
done

echo "build a: ${hashes[0]}"
echo "build b: ${hashes[1]}"
if [ "${hashes[0]}" != "${hashes[1]}" ]; then
  echo "reproducible-build: the two builds differ" >&2
  exit 1
fi
echo "reproducible-build: identical"
