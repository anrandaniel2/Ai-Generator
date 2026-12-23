#!/bin/bash
set -e
bash tools/build-native.sh arm64-v8a x86_64
ls -la android/app/src/main/jniLibs/*
cd android
# One key for every build, so that a new version installs over the last.
key=~/.android/debug.keystore
[ -f $key ] || { mkdir -p ~/.android; keytool -genkeypair -keystore $key -storepass android -keypass android -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10950 -dname "CN=Android Debug,O=Android,C=US"; }
gradle --no-daemon -q assembleRelease assembleDebug
apksigner=$(ls -d $ANDROID_HOME/build-tools/*/apksigner | tail -1)
$apksigner verify --print-certs app/build/outputs/apk/release/*.apk
aapt2=${apksigner%apksigner}aapt2
if $aapt2 dump xmltree app/build/outputs/apk/release/*.apk --file AndroidManifest.xml | grep -q 'debuggable.*true'; then echo "the release can be debugged"; exit 1; fi
ls -la app/build/outputs/apk/*/
