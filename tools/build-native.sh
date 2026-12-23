#!/bin/bash
# Builds librobloxcreator.so into the app's jniLibs, and copies the data file
# Rustudio ships with. After Rustudio's tools/android/build-apk.sh.
#   tools/build-native.sh [arm64-v8a] [x86_64]
set -euo pipefail
cd "$(dirname "$0")/.."
SDK=${ANDROID_SDK_ROOT:-${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}}
NDK=${ANDROID_NDK_HOME:-$(ls -1d "$SDK"/ndk/27.* | sort -V | tail -n1)}
BIN=$(ls -d "$NDK"/toolchains/llvm/prebuilt/*/bin)
MAIN=android/app/src/main
[ $# -gt 0 ] || set -- arm64-v8a
for abi in "$@"; do
  case $abi in
    arm64-v8a) t=aarch64-linux-android ;;
    x86_64) t=x86_64-linux-android ;;
    *) echo "no such ABI: $abi" >&2; exit 2 ;;
  esac
  key=${t//-/_}
  env "CC_$key=$BIN/${t}28-clang" "CXX_$key=$BIN/${t}28-clang++" "AR_$key=$BIN/llvm-ar" \
    "CARGO_TARGET_${key^^}_LINKER=$BIN/${t}28-clang" \
    cargo build --manifest-path rust/Cargo.toml -p reel-android --lib --profile release-android --target "$t"
  mkdir -p "$MAIN/jniLibs/$abi"
  cp "rust/target/$t/release-android/librobloxcreator.so" "$MAIN/jniLibs/$abi/"
  if "$BIN/llvm-readelf" -d "$MAIN/jniLibs/$abi/librobloxcreator.so" | grep -q 'libc++_shared.so'; then
    cp "$(dirname "$BIN")/sysroot/usr/lib/$t/libc++_shared.so" "$MAIN/jniLibs/$abi/"
  fi
done
mkdir -p "$MAIN/assets/resources"
cp third_party/rustudio/api-dump.json "$MAIN/assets/resources/"
