#!/bin/sh
set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$repo_root"

export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"

archives=crates/ship-archives
cp Cargo.lock "$archives/Cargo.lock"
cargo tree --offline --manifest-path "$archives/Cargo.toml" >/dev/null

# The WebGPU generator writes the facade, native symbol table, C forwarder, and WebGPU API.
cargo run --offline -p subscript-typegpu-webgpu-gen -- "$repo_root"

scratch_dir=$(mktemp -d "${TMPDIR:-/tmp}/subscript-typegpu-regen.XXXXXX")
trap 'rm -rf -- "$scratch_dir"' EXIT HUP INT TERM

cargo run --offline -p subscript-typegpu-ui-atlas -- "$repo_root"

for program in programs/[bx]*.ts; do
  case "$program" in
    *.typegpu.ts) continue ;;
  esac
  cargo run --offline -p subscript-typegpu-gen -- gen "$program" --lib lib -o "$scratch_dir"
done

(cd "$scratch_dir" && find . -type f -name '*.wgsl') | while IFS= read -r wgsl; do
  cp "$scratch_dir/$wgsl" "programs/$wgsl"
done
