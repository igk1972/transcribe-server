#!/bin/sh
# Prints the licenses of everything linked into the binary: the Rust crates, then
# the C/C++ libraries that transcribe-cpp-sys vendors and cargo-about cannot see.
set -eu
cd "$(dirname "$0")/.."

cargo about generate --locked about.hbs
manifest=$(cargo metadata --locked --format-version 1 |
  jq -er '.packages[] | select(.name == "transcribe-cpp-sys") | .manifest_path')
echo "# transcribe.cpp"
echo
cat "$(dirname "$manifest")/THIRD-PARTY-LICENSES.md"
