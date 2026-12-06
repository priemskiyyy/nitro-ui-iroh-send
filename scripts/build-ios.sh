#!/usr/bin/env bash
# Builds iroh_send_core for iOS devices and the simulator, into the xcframework package/Package.swift links: arm64
# for devices, and arm64 and x86_64 for the simulator on Apple silicon and Intel Macs. The framework carries
# include/, with the C header and a module map, so Swift imports the library as IrohSendCore.
#
# The library is built on its own, as a staticlib: built alongside the rlib the tests use, it would skip link-time
# optimisation. The debug information Rust's standard library comes with is stripped.
#
# Each target's release build takes a few minutes and a gigabyte of target/, so while working on one Mac, name only
# what it runs: SLICES=simulator builds the simulator's arm64 alone, SLICES=device the phones'.
#
#   scripts/build-ios.sh
#   SLICES=simulator scripts/build-ios.sh
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo > /dev/null || source "$HOME/.cargo/env"
library=libiroh_send_core.a
output=package/Frameworks/IrohSendCore.xcframework
slices=${SLICES:-all}
device_targets=aarch64-apple-ios
simulator_targets="aarch64-apple-ios-sim x86_64-apple-ios"
if [ "$slices" = simulator ]; then
  device_targets=
  simulator_targets=aarch64-apple-ios-sim
fi
if [ "$slices" = device ]; then
  simulator_targets=
fi
for target in $device_targets $simulator_targets; do
  IPHONEOS_DEPLOYMENT_TARGET=16.0 cargo rustc --release --quiet --lib --crate-type staticlib --target "$target"
  xcrun strip -S "target/$target/release/$library"
done
arguments=()
for target in $device_targets; do
  arguments+=(-library "target/$target/release/$library" -headers include)
done
if [ -n "$simulator_targets" ]; then
  simulator=target/ios-simulator
  mkdir -p "$simulator"
  # shellcheck disable=SC2046
  lipo -create $(for target in $simulator_targets; do echo "target/$target/release/$library"; done) \
    -output "$simulator/$library"
  arguments+=(-library "$simulator/$library" -headers include)
fi
rm -rf "$output"
xcodebuild -create-xcframework "${arguments[@]}" -output "$output" > /dev/null
du -sh "$output"/*/
