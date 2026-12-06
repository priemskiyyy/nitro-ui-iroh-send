#!/usr/bin/env bash
# Builds iroh_send_core for Android, as package/android/nitro-ui.cmake links it: a static library for each of the ABIs
# NitroUI builds: arm64-v8a for phones and an Apple Silicon Mac's emulator, x86_64 for an Intel Mac's.
#
# ring, the TLS backend, compiles C and assembly, and iroh-relay links a shared library of its own, so the build
# needs the NDK's clang for Android 8 (API 26), as NitroUI targets, and its llvm-ar. The JNI bridge in
# package/android/jni includes the C header, which is copied next to the libraries.
#
# The library is built on its own, as a staticlib: built alongside the rlib the tests use, it would skip link-time
# optimisation. The debug information and the LLVM bitcode Rust's prebuilt libraries come with are stripped, with the
# NDK's llvm-objcopy.
#
# ABIS picks the ABIs, to save building one nobody runs. The demo then builds for those alone with
# ORG_GRADLE_PROJECT_nitroUIAbis=arm64-v8a.
#
#   scripts/build-android.sh                  # arm64-v8a and x86_64, as NitroUI builds by default
#   ABIS=arm64-v8a scripts/build-android.sh
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo > /dev/null || source "$HOME/.cargo/env"
sdk=${ANDROID_HOME:-$HOME/Library/Android/sdk}
ndk=${ANDROID_NDK_HOME:-}
# Without ANDROID_NDK_HOME, the newest NDK the SDK has. A missing folder ends in the message below, not in find's.
if [ -z "$ndk" ] && [ -d "$sdk/ndk" ]; then
  ndk=$(find "$sdk/ndk" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -1)
fi
objcopy=
if [ -n "$ndk" ] && [ -d "$ndk/toolchains/llvm/prebuilt" ]; then
  objcopy=$(find "$ndk/toolchains/llvm/prebuilt" -path "*/bin/llvm-objcopy" | head -1)
fi
if [ -z "$objcopy" ]; then
  echo "No llvm-objcopy in the NDK at ${ndk:-$sdk/ndk}: set ANDROID_NDK_HOME" >&2
  exit 1
fi
toolchain=$(dirname "$objcopy")
library=libiroh_send_core.a
for pair in aarch64-linux-android:arm64-v8a x86_64-linux-android:x86_64; do
  target=${pair%%:*}
  abi=${pair##*:}
  if [[ " ${ABIS:-arm64-v8a x86_64} " != *" $abi "* ]]; then
    continue
  fi
  variable=$(echo "$target" | tr '[:lower:]-' '[:upper:]_')
  env "CC_${target//-/_}=$toolchain/${target}26-clang" "AR_${target//-/_}=$toolchain/llvm-ar" \
    "CARGO_TARGET_${variable}_LINKER=$toolchain/${target}26-clang" \
    cargo rustc --release --quiet --lib --crate-type staticlib --target "$target"
  mkdir -p "package/android/libs/$abi"
  "$objcopy" --strip-debug --remove-section=.llvmbc --remove-section=.llvmcmd \
    "target/$target/release/$library" "package/android/libs/$abi/$library"
done
mkdir -p package/android/libs/include
cp include/iroh_send_core.h package/android/libs/include/
du -sh package/android/libs/*/
